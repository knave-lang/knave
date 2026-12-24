use rustc_hash::FxHashMap;

use super::copied_read::CopiedRead;
use super::copy_key::CopyKey;
use super::copy_pins::CopyPins;
use super::planned_copy::PlannedCopy;
use super::starting_type::StartingType;
use crate::core::FieldLabel;
use crate::types::copy::CopyRules;
use crate::types::generalization::MentionedGenerics;
use crate::types::open_read::OpenRead;
use crate::types::scheme_match::SchemeMatch;
use crate::types::ty::{GenericId, GenericParam, Type};
use crate::types::typed::{
    TypedDefinition, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr,
};
use crate::types::unborrowed::Unborrowed;

type Substitution = FxHashMap<GenericId, Type>;

pub(super) struct CopyingReader<'p> {
    program: &'p TypedProgram,
    definition: &'p TypedDefinition,
}

impl<'p> CopyingReader<'p> {
    pub(super) fn new(program: &'p TypedProgram, definition: &'p TypedDefinition) -> Self {
        Self {
            program,
            definition,
        }
    }

    pub(super) fn key_at(&self, site: &Type) -> Option<CopyKey> {
        let bound = self.bound_at(site)?;
        let owners = (self.owners())
            .map(|owner| self.owner_at(owner, &bound))
            .collect::<Option<Vec<Type>>>()?;
        Some(CopyKey {
            reader: self.definition.binding,
            owners,
        })
    }

    pub(super) fn lacks_field_at(&self, site: &Type) -> bool {
        let bound = self.bound_at(site).unwrap_or_default();
        self.owners().any(|owner| {
            let passed = bound.get(&owner).map(Unborrowed::of);
            passed.is_some_and(|passed| passed.is_concrete() && !self.declares_reads(owner, passed))
        })
    }

    pub(super) fn pins_at(&self, site: &Type) -> Substitution {
        let mut pins = self.bound_at(site).unwrap_or_default();
        pins.retain(|generic, _| !self.is_read(*generic));
        pins
    }

    pub(super) fn copy(&self, key: CopyKey, pins: &CopyPins) -> PlannedCopy {
        let owners: Substitution = self.owners().zip(key.owners.iter().cloned()).collect();
        let mut known = pins.agreed();
        known.extend(owners.clone());
        let mut reads = Vec::new();
        self.collect_reads(&self.definition.value, &self.with_reads(owners), &mut reads);
        PlannedCopy {
            key,
            starting: self.starting_type(&known),
            reads,
        }
    }

    fn starting_type(&self, known: &Substitution) -> StartingType {
        let decided_by_body = |part: &Type| {
            part.is_concrete() || self.reads_from_fields().any(|read| part.mentions(read))
        };
        StartingType::new(&self.definition.scheme.body, known, decided_by_body)
    }

    pub(super) fn substitution(&self, key: &CopyKey) -> Substitution {
        self.with_reads(self.owners().zip(key.owners.iter().cloned()).collect())
    }

    fn owners(&self) -> impl Iterator<Item = GenericId> + '_ {
        (self.definition.scheme.params.iter())
            .filter(|param| self.field_reads(param).next().is_some())
            .map(|param| param.id)
            .filter(|owner| !self.is_read(*owner))
    }

    fn is_read(&self, generic: GenericId) -> bool {
        self.reads_from_fields().any(|read| read == generic)
    }

    fn reads_from_fields(&self) -> impl Iterator<Item = GenericId> + '_ {
        let params = self.definition.scheme.params.iter();
        params.flat_map(|param| {
            (self.field_reads(param))
                .flat_map(|(_, read)| MentionedGenerics::of(read).into_ids())
                .filter(|read| *read != param.id)
        })
    }

    fn field_reads<'s>(
        &'s self,
        param: &'s GenericParam,
    ) -> impl Iterator<Item = (&'s str, &'s Type)> {
        let fields = (self.program.declarations.traits().rust_paths()).field_traits();
        (param.bounds.iter()).filter_map(move |bound| {
            let field = fields.bindings().field_of(bound.binding)?;
            Some((&**field, bound.argument.as_ref()?))
        })
    }

    fn bound_at(&self, site: &Type) -> Option<Substitution> {
        let mut bound = Substitution::default();
        SchemeMatch::bind(&self.definition.scheme.body, site, &mut bound).then_some(bound)
    }

    fn owner_at(&self, owner: GenericId, bound: &Substitution) -> Option<Type> {
        let passed = bound.get(&owner)?;
        let owned = Unborrowed::of(passed);
        let is_struct = matches!(owned, Type::Named(..)) && owned.is_concrete();
        let is_copied = is_struct
            && self.declares_reads(owner, owned)
            && (passed == owned || self.takes_only_whole(owner));
        is_copied.then(|| owned.clone())
    }

    fn declares_reads(&self, owner: GenericId, passed: &Type) -> bool {
        let params = self.definition.scheme.params.iter();
        (params.filter(|param| param.id == owner))
            .flat_map(|param| self.field_reads(param))
            .all(|(field, _)| self.read_of(passed, field).is_some())
    }

    fn takes_only_whole(&self, owner: GenericId) -> bool {
        let Type::Function(_, parameters, _) = &self.definition.scheme.body else {
            return false;
        };
        let whole = |parameter: &Type| {
            Unborrowed::of(parameter) == &Type::Generic(owner) || !parameter.mentions(owner)
        };
        parameters.iter().all(whole)
    }

    fn with_reads(&self, mut known: Substitution) -> Substitution {
        loop {
            let found = self.reads_of_known(&known);
            if found.is_empty() {
                return known;
            }
            known.extend(found);
        }
    }

    fn reads_of_known(&self, known: &Substitution) -> Substitution {
        let mut found = Substitution::default();
        for param in &self.definition.scheme.params {
            let Some(owner) = known.get(&param.id) else {
                continue;
            };
            for (field, read) in self.field_reads(param) {
                if let Some(known_read) = self.read_of(owner, field) {
                    SchemeMatch::bind(read, &known_read, &mut found);
                }
            }
        }
        found.retain(|generic, _| !known.contains_key(generic));
        found
    }

    fn read_of(&self, owner: &Type, field: &str) -> Option<Type> {
        let Type::Named(binding, arguments) = Unborrowed::of(owner) else {
            return None;
        };
        let declarations = &self.program.declarations;
        let definition = declarations.types().structs().get(*binding)?;
        OpenRead::new(CopyRules::new(declarations, &self.program.generics))
            .instantiated(definition, field, arguments)
            .map(|found| found.read)
    }

    fn collect_reads(&self, expr: &TypedExpr, known: &Substitution, reads: &mut Vec<CopiedRead>) {
        if let TypedExprKind::Struct(TypedStructExpr::Field(value, label)) = &expr.kind {
            reads.extend(self.copied_read(&value.ty, label, known));
        }
        for child in expr.children() {
            self.collect_reads(child, known, reads);
        }
    }

    fn copied_read(
        &self,
        value: &Type,
        label: &FieldLabel,
        known: &Substitution,
    ) -> Option<CopiedRead> {
        if value.is_concrete() {
            return None;
        }
        let passed = value.substitute(known);
        let owner = Unborrowed::of(&passed);
        Some(CopiedRead {
            span: label.span,
            field: label.name.clone(),
            read: self.read_of(owner, &label.name)?,
            owner: owner.clone(),
        })
    }
}
