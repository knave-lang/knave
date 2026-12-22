use rustc_hash::FxHashSet;

use super::emitted_types::EmittedTypes;
use super::types::RustTypes;
use crate::types::{Bound, GenericId, GenericParam, Scheme, TraitTable, Type, TypedProgram};

pub(super) struct GenericDeclarations<'t, 'a> {
    program: &'a TypedProgram,
    traits: &'a TraitTable,
    emitted: EmittedTypes<'a>,
    types: &'t RustTypes<'a>,
}

impl<'t, 'a> GenericDeclarations<'t, 'a> {
    const MAYBE_UNSIZED: &'static str = "?Sized";
    const SIZED_TRAITS: [&'static str; 3] = ["Clone", "Copy", "Default"];
    const PREDICATE_SUBJECT: &'static str = "{0}";
    const NUMBER_TRAIT: &'static str = "crate::rt::Number";
    const RUNTIME_SUPERTRAITS: [(&'static str, &'static [&'static str]); 4] = [
        ("crate::rt::Number", &["Copy", "PartialOrd", "PartialEq"]),
        (
            "crate::rt::Signed",
            &["crate::rt::Number", "Copy", "PartialOrd", "PartialEq"],
        ),
        (
            "crate::rt::Float",
            &[
                "crate::rt::Signed",
                "crate::rt::Number",
                "Copy",
                "PartialOrd",
                "PartialEq",
            ],
        ),
        (
            "crate::rt::Integer",
            &["crate::rt::Number", "Copy", "PartialOrd", "PartialEq"],
        ),
    ];

    pub(super) fn new(
        program: &'a TypedProgram,
        emitted: EmittedTypes<'a>,
        types: &'t RustTypes<'a>,
    ) -> Self {
        Self {
            program,
            traits: program.declarations.traits().table(),
            emitted,
            types,
        }
    }

    pub(super) fn of_scheme(
        &self,
        scheme: &Scheme,
        literal_generics: &FxHashSet<GenericId>,
    ) -> String {
        self.list(&scheme.params, &scheme.body, literal_generics)
    }

    pub(super) fn of_implementor(&self, params: &[GenericParam], implementor: &Type) -> String {
        self.list(params, implementor, &FxHashSet::default())
    }

    fn list(
        &self,
        params: &[GenericParam],
        signature: &Type,
        literal_generics: &FxHashSet<GenericId>,
    ) -> String {
        if params.is_empty() {
            return String::new();
        }
        let declared = self.each(params, signature, literal_generics);
        format!("<{}>", declared.join(", "))
    }

    pub(super) fn each(
        &self,
        params: &[GenericParam],
        signature: &Type,
        literal_generics: &FxHashSet<GenericId>,
    ) -> Vec<String> {
        params
            .iter()
            .map(|param| self.generic_declaration(param, signature, literal_generics))
            .collect()
    }

    pub(super) fn where_clause(&self, params: &[GenericParam]) -> String {
        let predicates: Vec<String> = params
            .iter()
            .flat_map(|param| {
                let name = self.types.name_of(param);
                self.bound_paths(param)
                    .into_iter()
                    .filter(|path| Self::is_predicate(path))
                    .map(move |predicate| predicate.replace(Self::PREDICATE_SUBJECT, &name))
            })
            .collect();
        if predicates.is_empty() {
            return String::new();
        }
        format!(" where {}", predicates.join(", "))
    }

    fn generic_declaration(
        &self,
        param: &GenericParam,
        signature: &Type,
        literal_generics: &FxHashSet<GenericId>,
    ) -> String {
        let name = self.types.name_of(param);
        let converts_literals = literal_generics.contains(&param.id);
        let mut bounds = self.bound_paths(param);
        bounds.retain(|path| !Self::is_predicate(path));
        if converts_literals && !Self::is_covered(Self::NUMBER_TRAIT, &bounds) {
            bounds.push(Self::NUMBER_TRAIT.to_string());
        }
        if !converts_literals && self.needs_maybe_unsized(param, signature) {
            bounds.push(Self::MAYBE_UNSIZED.to_string());
        }
        if bounds.is_empty() {
            name
        } else {
            format!("{name}: {}", bounds.join(" + "))
        }
    }

    fn is_predicate(path: &str) -> bool {
        path.contains(Self::PREDICATE_SUBJECT)
    }

    fn needs_maybe_unsized(&self, param: &GenericParam, signature: &Type) -> bool {
        !Self::holds_by_value(signature, param.id)
            && (self.emitted.is_unsized(param.id) || self.redeclares_self(param))
            && !self.requires_sized(param)
    }

    fn redeclares_self(&self, param: &GenericParam) -> bool {
        self.types.name_of(param) != RustTypes::generic_name(param)
    }

    fn requires_sized(&self, param: &GenericParam) -> bool {
        param
            .bounds
            .iter()
            .chain(
                self.program
                    .implied_bounds
                    .get(&param.id)
                    .into_iter()
                    .flatten(),
            )
            .any(|bound| self.bound_requires_sized(bound))
    }

    fn bound_requires_sized(&self, bound: &Bound) -> bool {
        self.traits.get(bound.binding).is_some_and(|rust_trait| {
            Self::SIZED_TRAITS.contains(&rust_trait.path.as_ref())
                || Self::supertraits(&rust_trait.path).contains(&"Copy")
        })
    }

    fn holds_by_value(signature: &Type, generic: GenericId) -> bool {
        match signature {
            Type::Generic(found) => *found == generic,
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                !matches!(**inner, Type::Generic(_)) && Self::holds_by_value(inner, generic)
            }
            Type::Named(_, parts) => parts.iter().any(|part| Self::holds_by_value(part, generic)),
            Type::Function(_, parameters, result) => parameters
                .iter()
                .chain(std::iter::once(result.as_ref()))
                .any(|part| Self::holds_by_value(part, generic)),
            Type::Var(_) | Type::Primitive(_) | Type::TraitObject(_) => false,
        }
    }

    pub(super) fn is_number(&self, ty: &Type) -> bool {
        match ty {
            Type::Primitive(primitive) => primitive.is_integer() || primitive.is_float(),
            Type::Generic(generic) => self.program.generics.get(generic).is_some_and(|param| {
                Self::is_covered(Self::NUMBER_TRAIT, &self.bound_paths(param))
            }),
            _ => false,
        }
    }

    fn bound_paths(&self, param: &GenericParam) -> Vec<String> {
        let mut bounds = self.declared_bounds(param);
        self.add_implied_bounds(param, &mut bounds);
        bounds
    }

    fn declared_bounds(&self, param: &GenericParam) -> Vec<String> {
        param
            .bounds
            .iter()
            .filter(|bound| {
                !param.bounds.iter().any(|other| {
                    other.binding != bound.binding && self.traits.implies(other, bound, param.id)
                })
            })
            .filter_map(|bound| self.types.trait_path(bound))
            .collect()
    }

    fn add_implied_bounds(&self, param: &GenericParam, bounds: &mut Vec<String>) {
        let implied = self
            .program
            .implied_bounds
            .get(&param.id)
            .cloned()
            .unwrap_or_default();
        for implied in &implied {
            if param
                .bounds
                .iter()
                .any(|bound| self.traits.implies(bound, implied, param.id))
            {
                continue;
            }
            if let Some(path) = self.types.trait_path(implied)
                && !Self::is_covered(&path, bounds)
            {
                bounds.push(path);
            }
        }
    }

    fn is_covered(path: &str, bounds: &[String]) -> bool {
        bounds
            .iter()
            .any(|bound| bound == path || Self::supertraits(bound).contains(&path))
    }

    fn supertraits(path: &str) -> &'static [&'static str] {
        Self::RUNTIME_SUPERTRAITS
            .iter()
            .find(|(runtime_trait, _)| *runtime_trait == path)
            .map_or(&[], |(_, supertraits)| *supertraits)
    }
}
