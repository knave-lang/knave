use super::bounds::{BoundOrigin, BoundOrigins};
use super::obligation_queue::{Obligation, ObligationSite};
use super::ty::{Bound, Type};
use super::unifier::Unifier;
use crate::core::BindingId;

pub(super) struct CopyRequirement<'u> {
    copy_trait: Option<BindingId>,
    unifier: &'u mut Unifier,
}

impl<'u> CopyRequirement<'u> {
    pub(super) fn new(copy_trait: Option<BindingId>, unifier: &'u mut Unifier) -> Self {
        Self {
            copy_trait,
            unifier,
        }
    }

    pub(super) fn require(&mut self, value: &Type, origins: BoundOrigins) {
        let Some(copy) = self.copy_trait else {
            return;
        };
        let bound = Bound::plain(copy).from_origins(origins);
        match self.unifier.shallow(value) {
            Type::Var(var) => self.unifier.add_bound(var, bound),
            built => self.require_of_parts(built, bound),
        }
    }

    fn require_of_parts(&mut self, built: Type, bound: Bound) {
        let implementor = self.unifier.resolve(&built);
        let copied_at = (bound.origins.as_slice().iter()).find_map(BoundOrigin::copied_at);
        if let Some(span) = copied_at.filter(|_| implementor.has_vars()) {
            self.unifier.obligations().defer(Obligation {
                bound,
                implementor,
                site: ObligationSite { span },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::types::Type;
    use crate::types::bounds::BoundOrigins;
    use crate::types::passing::PassingFixture;

    #[test]
    fn a_variable_gets_the_copy_bound() {
        let mut fixture = PassingFixture::new();
        let open = fixture.unifier().fresh();
        fixture
            .copy_requirement()
            .require(&open, BoundOrigins::none());
        let Type::Var(var) = open else {
            unreachable!("fresh makes a variable")
        };
        let copy = fixture.copy_trait();
        assert!(
            fixture
                .unifier()
                .bounds(var)
                .iter()
                .any(|bound| bound.binding == copy)
        );
    }
}
