use super::copy_context::CopyContext;
use super::waived_scheme::WaivedScheme;
use crate::core::BindingId;
use crate::types::fields::FieldTraitBindings;
use crate::types::generic_registry::GenericRegistry;
use crate::types::ty::Scheme;

pub(in crate::types) struct BoundWaiver<'a> {
    copies: &'a CopyContext,
    fields: &'a FieldTraitBindings,
    generics: &'a GenericRegistry,
}

impl<'a> BoundWaiver<'a> {
    pub(in crate::types) fn new(
        copies: &'a CopyContext,
        fields: &'a FieldTraitBindings,
        generics: &'a GenericRegistry,
    ) -> Self {
        Self {
            copies,
            fields,
            generics,
        }
    }

    pub(in crate::types) fn waived(
        &self,
        callee: BindingId,
        scheme: &Scheme,
        callers: &[BindingId],
    ) -> Option<Scheme> {
        (self.copies.waives_bounds(callee, callers))
            .then(|| WaivedScheme::new(scheme, self.fields, self.generics).waived())
    }
}
