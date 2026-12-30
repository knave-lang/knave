use super::bounds::BoundOrigins;
use super::obligations::{Obligation, ObligationSite};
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

    pub(super) fn require(&mut self, value: &Type, origins: BoundOrigins, site: ObligationSite) {
        let Some(copy_trait) = self.copy_trait else {
            return;
        };
        let bound = Bound::plain(copy_trait).from_origins(origins);
        match self.unifier.resolve(value) {
            Type::Var(var) => self.unifier.add_bound(var, bound),
            implementor if implementor.has_vars() => {
                self.unifier.obligations().defer(Obligation {
                    bound,
                    implementor,
                    site,
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::source::{SourceId, Span};
    use crate::types::Type;
    use crate::types::bounds::BoundOrigins;
    use crate::types::obligations::ObligationSite;
    use crate::types::passing::PassingFixture;

    struct RequirementFixture {
        passing: PassingFixture,
    }

    impl RequirementFixture {
        fn new() -> Self {
            Self {
                passing: PassingFixture::new(),
            }
        }

        fn open(&mut self) -> Type {
            self.passing.unifier().fresh()
        }

        fn require_copy_of(&mut self, value: &Type) {
            let site = ObligationSite {
                span: Span::new(SourceId::new(0), 0..1),
            };
            (self.passing.copy_requirement()).require(value, BoundOrigins::none(), site);
        }

        fn implementors_that_need_copy(&mut self) -> Vec<Type> {
            let copy = self.passing.copy_trait();
            (self.passing.unifier().obligations().take().into_iter())
                .filter(|obligation| obligation.bound.binding == copy)
                .map(|obligation| obligation.implementor)
                .collect()
        }
    }

    #[test]
    fn a_variable_gets_the_copy_bound() {
        let mut fixture = RequirementFixture::new();
        let open = fixture.open();
        fixture.require_copy_of(&open);
        let Type::Var(var) = open else {
            unreachable!("fresh makes a variable")
        };
        let copy = fixture.passing.copy_trait();
        let bounds = fixture.passing.unifier().bounds(var);
        assert!(bounds.iter().any(|bound| bound.binding == copy));
    }

    #[test]
    fn a_type_with_an_open_part_must_implement_copy() {
        let mut fixture = RequirementFixture::new();
        let partly_open = Type::shared(fixture.open());
        fixture.require_copy_of(&partly_open);
        assert_eq!(fixture.implementors_that_need_copy(), [partly_open]);
    }

    #[test]
    fn a_known_type_needs_nothing() {
        let mut fixture = RequirementFixture::new();
        fixture.require_copy_of(&Type::unit());
        assert_eq!(fixture.implementors_that_need_copy(), []);
    }
}
