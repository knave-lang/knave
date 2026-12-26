use super::owned_bindings::OwnedBindings;
use super::undecided_copies::UndecidedCopies;
use crate::core::BindingId;
use crate::types::{CopyRules, Type, TypeDeclarations};

pub(super) struct PossibleCopies<'a, 'b> {
    copy: &'a CopyRules<'a>,
    undecided: UndecidedCopies<'a>,
    bound: &'a OwnedBindings<'b>,
}

impl<'a, 'b> PossibleCopies<'a, 'b> {
    pub(super) fn new(
        copy: &'a CopyRules<'a>,
        types: &'a TypeDeclarations,
        bound: &'a OwnedBindings<'b>,
    ) -> Self {
        Self {
            copy,
            undecided: UndecidedCopies::new(copy, types),
            bound,
        }
    }

    pub(super) fn may_copy(&self, part: &Type, root: BindingId) -> bool {
        self.copy
            .path_rules()
            .hold_when(part, |inner| self.answer(inner, root))
    }

    pub(super) fn may_copy_for_some_types(&self, part: &Type, root: BindingId) -> bool {
        self.copy
            .path_rules()
            .hold_for_some_instance_when(part, |inner| self.answer(inner, root))
    }

    fn answer(&self, inner: &Type, root: BindingId) -> Option<bool> {
        match inner {
            Type::Function(..) => Some(!self.bound.is_owned(root)),
            Type::Named(..) => self.undecided.include(inner).then_some(true),
            _ => inner.is_held_as_view().then_some(true),
        }
    }
}
