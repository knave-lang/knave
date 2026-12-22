use super::super::bounds::{BoundOrigin, BoundOrigins};
use super::super::fields::FieldTraitBindings;
use super::super::generic_registry::GenericRegistry;
use super::super::inferred_at::InferredAt;
use super::super::inferred_read::InferredRead;
use super::super::ty::{Bound, GenericId, Scheme, Type};

pub(super) struct WaivedScheme<'s> {
    scheme: &'s Scheme,
    bindings: &'s FieldTraitBindings,
    generics: &'s GenericRegistry,
}

impl<'s> WaivedScheme<'s> {
    pub(super) fn new(
        scheme: &'s Scheme,
        bindings: &'s FieldTraitBindings,
        generics: &'s GenericRegistry,
    ) -> Self {
        Self {
            scheme,
            bindings,
            generics,
        }
    }

    pub(super) fn waived(&self) -> Scheme {
        let mut waived = self.scheme.clone();
        for param in &mut waived.params {
            if self.is_read(param.id) {
                param.bounds.retain(|bound| bound.argument.is_some());
            }
            for bound in &mut param.bounds {
                self.settle_chosen_read(bound);
            }
        }
        waived
    }

    fn settle_chosen_read(&self, bound: &mut Bound) {
        if let Some(Type::Generic(read)) = bound.argument
            && self.generics.literal(read).is_none()
        {
            bound.origins = Self::settled(&bound.origins);
        }
    }

    fn settled(origins: &BoundOrigins) -> BoundOrigins {
        let mut settled = BoundOrigins::none();
        for read in InferredAt::of(origins).spans() {
            settled.add(BoundOrigin::InferredRead(InferredRead::settled(read)));
        }
        settled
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
