use super::owned_bindings::OwnedBindings;
use crate::core::BindingId;
use crate::types::{CopyRules, Type, TypeDeclarations};

pub(super) struct PossibleCopies<'a, 'b> {
    copy: &'a CopyRules<'a>,
    types: &'a TypeDeclarations,
    bound: &'a OwnedBindings<'b>,
}

impl<'a, 'b> PossibleCopies<'a, 'b> {
    pub(super) fn new(
        copy: &'a CopyRules<'a>,
        types: &'a TypeDeclarations,
        bound: &'a OwnedBindings<'b>,
    ) -> Self {
        Self { copy, types, bound }
    }

    pub(super) fn may_copy(&self, part: &Type, root: BindingId) -> bool {
        self.copy
            .of_the_trait()
            .hold_when(part, |inner| self.answer(inner, root))
    }

    pub(super) fn may_copy_for_some_types(&self, part: &Type, root: BindingId) -> bool {
        self.copy
            .of_the_trait()
            .hold_for_some_instance_when(part, |inner| self.answer(inner, root))
    }

    fn answer(&self, inner: &Type, root: BindingId) -> Option<bool> {
        match inner {
            Type::Function(..) => Some(!self.bound.is_owned(root)),
            Type::Named(named, _) => self.is_undecided(inner, *named).then_some(true),
            _ => inner.is_held_as_view().then_some(true),
        }
    }

    fn is_undecided(&self, inner: &Type, named: BindingId) -> bool {
        self.is_written_in_rust(named)
            && !self.owns_its_items(named)
            && !self.copies_with_its_parts(inner)
    }

    fn is_written_in_rust(&self, named: BindingId) -> bool {
        self.types.rust_types().get(named).is_some() || self.types.enums().is_rust(named)
    }

    fn owns_its_items(&self, named: BindingId) -> bool {
        let rust_types = self.types.rust_types();
        rust_types.is_vector(named)
            || rust_types.is_box(named)
            || rust_types.is_iterator(named)
            || rust_types.map_kind(named).is_some()
    }

    fn copies_with_its_parts(&self, whole: &Type) -> bool {
        self.copy
            .of_the_trait()
            .hold_when(whole, |inner| (inner != whole).then_some(true))
    }
}
