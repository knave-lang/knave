use rustc_hash::FxHashSet;

use super::type_memo::TypeMemo;
use crate::core::{BindingId, RustDrop};
use crate::types::{Type, TypeDeclarations, TypedProgram};

pub struct HiddenBorrows<'p> {
    types: &'p TypeDeclarations,
    known: TypeMemo,
}

impl<'p> HiddenBorrows<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            types: program.declarations.types(),
            known: TypeMemo::default(),
        }
    }

    pub fn may_be_in(&self, ty: &Type) -> bool {
        (self.known).answer(ty, |ty| self.are_reached(ty, &mut FxHashSet::default()))
    }

    fn are_reached(&self, ty: &Type, visited: &mut FxHashSet<BindingId>) -> bool {
        match ty {
            Type::TraitObject(_) => true,
            Type::Function(..) => false,
            Type::Named(binding, arguments) if self.may_hide_one(*binding, arguments) => true,
            Type::Named(binding, arguments) => {
                self.are_reached_in_any(arguments, visited)
                    || (visited.insert(*binding)
                        && self.are_reached_in_any(self.declared_parts(*binding), visited))
            }
            _ => self.are_reached_in_any(ty.parts(), visited),
        }
    }

    fn are_reached_in_any<'t>(
        &self,
        parts: impl IntoIterator<Item = &'t Type>,
        visited: &mut FxHashSet<BindingId>,
    ) -> bool {
        (parts.into_iter()).any(|part| self.are_reached(part, visited))
    }

    fn may_hide_one(&self, binding: BindingId, arguments: &[Type]) -> bool {
        (self.types.rust_types().get(binding)).is_some_and(|rust_type| {
            rust_type.drop == RustDrop::Unstated
                && (!rust_type.is_opaque() || arguments.iter().any(Type::holds_reference))
        })
    }

    fn declared_parts(&self, binding: BindingId) -> Vec<&Type> {
        let fields = (self.types.structs().get(binding).into_iter())
            .flat_map(|definition| definition.fields.iter().map(|(_, field)| field));
        let payloads = (self.types.enums().get(binding).into_iter())
            .flat_map(|definition| definition.payload_types());
        fields.chain(payloads).collect()
    }
}
