use rustc_hash::FxHashSet;

use super::field_types::FieldTypes;
use crate::core::BindingId;
use crate::types::declarations::TypeDeclarations;
use crate::types::ty::Type;

pub struct MutBorrows<'d> {
    fields: FieldTypes<'d>,
}

impl<'d> MutBorrows<'d> {
    pub fn new(declared: &'d TypeDeclarations) -> Self {
        Self {
            fields: FieldTypes::new(declared),
        }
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
                        && (self.fields.of(*head).into_iter())
                            .any(|part| self.are_held(part, visited))
            }
            _ => false,
        }
    }
}
