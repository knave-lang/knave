use super::holdings::{Holdings, HoldingsMarker};
use crate::types::{Borrow, Type, TypedArgument, TypedExpr};

#[derive(Clone, Copy)]
pub struct PassedValue<'w> {
    value: &'w TypedExpr,
    collapsed_references: usize,
    copied_references: Option<usize>,
    removed_references: usize,
}

impl<'w> PassedValue<'w> {
    pub fn of(argument: &'w TypedArgument, parameter: Option<&Type>) -> Self {
        let value = &argument.value;
        Self {
            value,
            collapsed_references: argument
                .layers_collapsed_onto_a_shared_reference()
                .unwrap_or_default(),
            copied_references: Self::references_copied_out_of(argument, parameter),
            removed_references: Self::references_removed_from(argument),
        }
    }

    fn references_removed_from(argument: &TypedArgument) -> usize {
        match argument.borrow {
            Borrow::Deref(references) => references,
            _ => argument
                .layers_collapsed_onto_a_shared_reference()
                .unwrap_or_default(),
        }
    }

    fn references_copied_out_of(
        argument: &TypedArgument,
        parameter: Option<&Type>,
    ) -> Option<usize> {
        let passed = argument.value.ty.reference_depth();
        match argument.borrow {
            Borrow::None | Borrow::Passthrough if passed > 1 => {
                Some(Self::references_left_of(passed, parameter?))
            }
            _ => Some(0),
        }
    }

    pub fn value(&self) -> &'w TypedExpr {
        self.value
    }

    pub fn collapsed_references(&self) -> usize {
        self.collapsed_references
    }

    pub fn copied_references(&self) -> Option<usize> {
        self.copied_references
    }

    pub fn removed_references(&self) -> usize {
        self.removed_references
    }

    pub fn marked_when_copied(&self, held: Holdings) -> Holdings {
        if self.may_copy_a_reference() {
            HoldingsMarker::from(held).mark_behind_a_copied_reference()
        } else {
            held
        }
    }

    fn may_copy_a_reference(&self) -> bool {
        self.copied_references != Some(0)
    }

    pub fn references_left_of(passed: usize, taken: &Type) -> usize {
        let kept = taken.depth_of_references_and_muts().max(1);
        passed.saturating_sub(kept)
    }
}

#[cfg(test)]
mod tests {
    use super::PassedValue;
    use crate::source::{SourceId, Span};
    use crate::types::{Borrow, RustLeaf, Type, TypedArgument};

    struct PassedReference;

    impl PassedReference {
        fn nested(depth: usize) -> Type {
            (0..depth).fold(Type::unit(), |ty, _| Type::shared(ty))
        }

        fn passed(depth: usize, borrow: Borrow) -> TypedArgument {
            let span = Span::new(SourceId::new(0), 0..0);
            let value = RustLeaf::new("r").typed(Self::nested(depth), span);
            TypedArgument { value, borrow }
        }

        fn copied(depth: usize, borrow: Borrow, parameter: Option<usize>) -> Option<usize> {
            let parameter = parameter.map(Self::nested);
            PassedValue::of(&Self::passed(depth, borrow), parameter.as_ref()).copied_references
        }

        fn removed(depth: usize, borrow: Borrow) -> usize {
            PassedValue::of(&Self::passed(depth, borrow), None).removed_references
        }

        fn collapsed(depth: usize, borrow: Borrow) -> usize {
            PassedValue::of(&Self::passed(depth, borrow), None).collapsed_references
        }
    }

    #[test]
    fn a_parameter_copies_out_of_the_references_that_its_type_does_not_have() {
        for borrow in [Borrow::None, Borrow::Passthrough] {
            assert_eq!(PassedReference::copied(3, borrow, Some(1)), Some(2));
            assert_eq!(PassedReference::copied(2, borrow, Some(2)), Some(0));
            assert_eq!(PassedReference::copied(1, borrow, Some(2)), Some(0));
        }
    }

    #[test]
    fn a_value_parameter_keeps_one_reference() {
        let passed = Borrow::Passthrough;
        assert_eq!(PassedReference::copied(2, passed, Some(0)), Some(1));
        assert_eq!(PassedReference::copied(1, passed, Some(0)), Some(0));
    }

    #[test]
    fn an_unknown_parameter_may_copy_out_of_a_nested_reference_only() {
        assert_eq!(PassedReference::copied(2, Borrow::Passthrough, None), None);
        assert_eq!(
            PassedReference::copied(1, Borrow::Passthrough, None),
            Some(0)
        );
    }

    #[test]
    fn a_borrow_or_a_dereference_copies_out_of_none() {
        assert_eq!(PassedReference::copied(2, Borrow::Shared, Some(1)), Some(0));
        assert_eq!(
            PassedReference::copied(2, Borrow::Deref(1), Some(0)),
            Some(0)
        );
    }

    #[test]
    fn a_dereference_and_a_collapse_remove_references() {
        assert_eq!(PassedReference::removed(2, Borrow::Deref(2)), 2);
        assert_eq!(PassedReference::removed(3, Borrow::Collapse(2)), 2);
        assert_eq!(PassedReference::removed(2, Borrow::Passthrough), 0);
    }

    #[test]
    fn only_a_collapse_drops_the_references_that_it_removes() {
        assert_eq!(PassedReference::collapsed(3, Borrow::Collapse(2)), 2);
        assert_eq!(PassedReference::collapsed(3, Borrow::Passthrough), 0);
    }
}
