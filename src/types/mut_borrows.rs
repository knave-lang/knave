use rustc_hash::FxHashSet;

use super::declarations::TypeDeclarations;
use super::ty::Type;
use crate::core::BindingId;

pub struct MutBorrows<'d> {
    declared: &'d TypeDeclarations,
}

impl<'d> MutBorrows<'d> {
    pub fn new(declared: &'d TypeDeclarations) -> Self {
        Self { declared }
    }

    pub fn are_held_by(&self, ty: &Type) -> bool {
        self.are_held(ty, &mut FxHashSet::default())
    }

    fn are_held(&self, ty: &Type, visited: &mut FxHashSet<BindingId>) -> bool {
        match ty {
            Type::Mut(..) => true,
            Type::Named(head, arguments) => {
                (arguments.iter()).any(|argument| self.are_held(argument, visited))
                    || visited.insert(*head)
                        && (self.declared_parts(*head).into_iter())
                            .any(|part| self.are_held(part, visited))
            }
            _ => false,
        }
    }

    fn declared_parts(&self, head: BindingId) -> Vec<&'d Type> {
        let fields = (self.declared.structs().get(head).into_iter())
            .flat_map(|structure| structure.fields.iter().map(|(_, field_type)| field_type));
        let payloads = (self.declared.enums().get(head).into_iter())
            .flat_map(|enumeration| enumeration.payload_types());
        fields.chain(payloads).collect()
    }
}
