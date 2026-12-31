use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{CopyRules, OpaqueTypes, Type, TypeDeclarations, TypedProgram};

pub(super) struct PlaceParts<'p> {
    types: &'p TypeDeclarations,
    parts: FxHashSet<Type>,
}

impl<'p> PlaceParts<'p> {
    pub(super) fn of(program: &'p TypedProgram, place: &Type) -> Option<Self> {
        let copy = CopyRules::new(&program.declarations, &program.generics);
        if !matches!(place, Type::Generic(_)) && !copy.is_copy(place) {
            return None;
        }
        let mut parts = Self {
            types: program.declarations.types(),
            parts: FxHashSet::default(),
        };
        parts.add(place).then_some(parts)
    }

    pub(super) fn include(&self, part: &Type) -> bool {
        self.parts.contains(&part.without_written_lifetimes())
    }

    pub(super) fn may_be_borrowed_in(&self, value: &Type) -> bool {
        OpaqueTypes::new(self.types.rust_types()).occur_in(value)
            || self.are_borrowed_in(value, &mut FxHashSet::default())
    }

    fn add(&mut self, part: &Type) -> bool {
        if !self.parts.insert(part.without_written_lifetimes()) {
            return true;
        }
        match part {
            Type::Generic(_) | Type::Primitive(_) | Type::Ref(..) => true,
            Type::Named(owner, arguments) => self.add_parts_held_by(*owner, arguments),
            Type::Var(_) | Type::Function(..) | Type::Mut(..) | Type::TraitObject(_) => false,
        }
    }

    fn add_parts_held_by(&mut self, owner: BindingId, arguments: &[Type]) -> bool {
        self.held_by(owner, arguments)
            .is_some_and(|held| held.iter().all(|part| self.add(part)))
    }

    fn held_by(&self, owner: BindingId, arguments: &[Type]) -> Option<Vec<Type>> {
        if let Some(definition) = self.types.structs().get(owner) {
            let fields = definition.instantiated_fields(arguments).into_iter();
            return Some(fields.map(|(_, field)| field).collect());
        }
        let definition = self.types.enums().get(owner)?;
        let payloads = (0..definition.variants.len())
            .filter_map(|variant| definition.instantiated_payload(variant, arguments));
        Some(payloads.flatten().collect())
    }

    fn are_borrowed_in(&self, value: &Type, visited: &mut FxHashSet<BindingId>) -> bool {
        match value {
            Type::Ref(_, referent) => {
                self.may_be_lent_as(referent) || self.are_borrowed_in(referent, visited)
            }
            Type::Named(owner, arguments) => {
                (arguments.iter()).any(|argument| self.are_borrowed_in(argument, visited))
                    || self.are_borrowed_in_the_definition_of(*owner, visited)
            }
            Type::Generic(_) | Type::Primitive(_) => false,
            Type::Var(_) | Type::Function(..) | Type::Mut(..) | Type::TraitObject(_) => true,
        }
    }

    fn are_borrowed_in_the_definition_of(
        &self,
        owner: BindingId,
        visited: &mut FxHashSet<BindingId>,
    ) -> bool {
        if !visited.insert(owner) {
            return false;
        }
        if let Some(definition) = self.types.structs().get(owner) {
            return (definition.field_types().into_iter())
                .any(|field| self.are_borrowed_in(field, visited));
        }
        (self.types.enums().get(owner)).is_some_and(|definition| {
            (definition.payload_types()).any(|payload| self.are_borrowed_in(payload, visited))
        })
    }

    fn may_be_lent_as(&self, referent: &Type) -> bool {
        self.include(referent) || !referent.is_concrete()
    }
}
