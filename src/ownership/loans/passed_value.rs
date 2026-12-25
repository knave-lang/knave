use crate::types::{Borrow, Type, TypedArgument, TypedExpr};

#[derive(Clone, Copy)]
pub struct PassedValue<'w> {
    pub value: &'w TypedExpr,
    pub dropped_references: usize,
}

impl<'w> PassedValue<'w> {
    pub fn of(argument: &'w TypedArgument, parameter: Option<&Type>) -> Self {
        let value = &argument.value;
        let dropped_references = match (argument.borrow, parameter) {
            (Borrow::Collapse(_), _) => argument
                .layers_collapsed_onto_a_shared_reference()
                .unwrap_or_default(),
            (Borrow::Deref(references), _) => references,
            (Borrow::None | Borrow::Passthrough, Some(parameter)) => {
                Self::references_left_by(parameter, &value.ty)
            }
            _ => 0,
        };
        Self {
            value,
            dropped_references,
        }
    }

    pub fn drops_a_reference(&self) -> bool {
        self.dropped_references > 0
    }

    pub fn references_left_by(parameter: &Type, passed: &Type) -> usize {
        let taken = parameter.depth_of_references_and_muts().max(1);
        passed.reference_depth().saturating_sub(taken)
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

        fn dropped(depth: usize, borrow: Borrow, parameter: Option<usize>) -> usize {
            let value =
                RustLeaf::new("r").typed(Self::nested(depth), Span::new(SourceId::new(0), 0..0));
            let parameter = parameter.map(Self::nested);
            PassedValue::of(&TypedArgument { value, borrow }, parameter.as_ref()).dropped_references
        }
    }

    #[test]
    fn a_parameter_drops_the_references_that_its_type_does_not_have() {
        for borrow in [Borrow::None, Borrow::Passthrough] {
            assert_eq!(PassedReference::dropped(3, borrow, Some(1)), 2);
            assert_eq!(PassedReference::dropped(2, borrow, Some(2)), 0);
            assert_eq!(PassedReference::dropped(1, borrow, Some(2)), 0);
        }
    }

    #[test]
    fn a_value_parameter_keeps_one_reference() {
        assert_eq!(PassedReference::dropped(2, Borrow::Passthrough, Some(0)), 1);
        assert_eq!(PassedReference::dropped(1, Borrow::Passthrough, Some(0)), 0);
    }

    #[test]
    fn a_dereference_drops_the_references_that_it_removes() {
        assert_eq!(PassedReference::dropped(2, Borrow::Deref(2), Some(0)), 2);
    }

    #[test]
    fn a_borrow_or_an_unknown_parameter_drops_none() {
        assert_eq!(PassedReference::dropped(2, Borrow::Shared, Some(1)), 0);
        assert_eq!(PassedReference::dropped(2, Borrow::Passthrough, None), 0);
    }

    #[test]
    fn a_collapse_drops_the_references_that_it_removes() {
        assert_eq!(PassedReference::dropped(3, Borrow::Collapse(2), Some(1)), 2);
    }
}
