use crate::types::bounds::BoundOrigin;
use crate::types::ty::TypeVar;
use crate::types::unifier::Unifier;

pub(in crate::types) struct ChangedValueBounds<'a> {
    unifier: &'a Unifier,
}

impl<'a> ChangedValueBounds<'a> {
    pub(in crate::types) fn new(unifier: &'a Unifier) -> Self {
        Self { unifier }
    }

    pub(in crate::types) fn hold_on_any(&self, vars: impl IntoIterator<Item = TypeVar>) -> bool {
        vars.into_iter().any(|var| self.hold_on(var))
    }

    pub(in crate::types) fn hold_on(&self, var: TypeVar) -> bool {
        (self.unifier.bounds(var).iter())
            .flat_map(|bound| bound.origins.as_slice())
            .any(BoundOrigin::keeps_a_write)
    }
}

#[cfg(test)]
mod tests {
    use super::ChangedValueBounds;
    use crate::source::{SourceId, Span};
    use crate::types::bounds::{BoundOrigin, BoundOrigins};
    use crate::types::copy::CopyingUse;
    use crate::types::passing::PassingFixture;
    use crate::types::ty::{Bound, Type};

    struct CopiedVariable;

    impl CopiedVariable {
        fn takes_a_changed_value(copying: fn(Span) -> CopyingUse) -> bool {
            let mut fixture = PassingFixture::new();
            let Type::Var(var) = fixture.unifier().fresh() else {
                unreachable!("fresh makes a variable")
            };
            let copied = copying(Span::new(SourceId::new(0), 0..1));
            let bound = Bound {
                origins: BoundOrigins::of(BoundOrigin::Copied(copied)),
                ..Bound::plain(fixture.copy_trait())
            };
            fixture.unifier().add_bound(var, bound);
            ChangedValueBounds::new(fixture.unifier()).hold_on(var)
        }
    }

    #[test]
    fn a_copy_beside_a_write_takes_the_changed_value() {
        assert!(CopiedVariable::takes_a_changed_value(
            CopyingUse::BesideWrite
        ));
    }

    #[test]
    fn a_copy_of_a_value_written_in_a_loop_takes_the_changed_value() {
        assert!(CopiedVariable::takes_a_changed_value(
            CopyingUse::WrittenInLoop
        ));
    }

    #[test]
    fn a_repeated_copy_takes_any_value() {
        assert!(!CopiedVariable::takes_a_changed_value(CopyingUse::Again));
    }
}
