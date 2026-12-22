use super::super::fields::FieldTraitBindings;
use super::super::ty::{GenericId, Scheme, Type};

pub(super) struct WaivedScheme<'s> {
    scheme: &'s Scheme,
    bindings: &'s FieldTraitBindings,
}

impl<'s> WaivedScheme<'s> {
    pub(super) fn new(scheme: &'s Scheme, bindings: &'s FieldTraitBindings) -> Self {
        Self { scheme, bindings }
    }

    pub(super) fn without_bounds_on_reads(&self) -> Scheme {
        let mut waived = self.scheme.clone();
        for param in &mut waived.params {
            if self.is_read(param.id) {
                param.bounds.retain(|bound| bound.argument.is_some());
            }
        }
        waived
    }

    fn is_read(&self, generic: GenericId) -> bool {
        self.reads().any(|read| read.mentions(generic))
    }

    fn reads(&self) -> impl Iterator<Item = &Type> {
        let bounds = self.scheme.params.iter().flat_map(|param| &param.bounds);
        bounds
            .filter(|bound| self.bindings.is_field_bound(bound))
            .filter_map(|bound| bound.argument.as_ref())
    }
}
