use super::borrow_depth::BorrowDepth;
use super::borrow_layers::BorrowLayers;
use super::borrowing_argument::BorrowingArgument;
use crate::types::{Borrow, PassedCall, Type, TypedArgument, TypedBinder, TypedExpr};

#[derive(Clone, Copy)]
pub(super) struct PassedArgument<'e> {
    argument: &'e TypedArgument,
    parameter: Option<&'e Type>,
}

impl<'e> PassedArgument<'e> {
    pub(super) fn in_call(call: PassedCall<'e>, position: usize) -> Option<Self> {
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        Some(Self {
            argument: call.arguments.get(position)?,
            parameter: parameters.get(position),
        })
    }

    pub(super) fn lending(
        borrowing: BorrowingArgument,
        call: PassedCall<'e>,
        layers: BorrowLayers,
    ) -> Option<Self> {
        Self::in_call(call, borrowing.position)
            .filter(|argument| argument.may_hold_a_borrow(borrowing.depth, layers))
    }

    pub(super) fn bound_to(parameter: &'e TypedBinder, argument: &'e TypedArgument) -> Self {
        Self {
            argument,
            parameter: Some(&parameter.ty),
        }
    }

    pub(super) fn value(&self) -> &'e TypedExpr {
        &self.argument.value
    }

    pub(super) fn lends_a_place(&self) -> bool {
        matches!(self.argument.borrow, Borrow::Shared | Borrow::Mutable)
    }

    pub(super) fn layers_removed(&self) -> usize {
        let passed = (self.parameter).map_or(0, Type::depth_of_references_and_muts);
        (self.value().ty.depth_of_references_and_muts()).saturating_sub(passed)
    }

    pub(super) fn may_hold_a_borrow(&self, depth: BorrowDepth, layers: BorrowLayers) -> bool {
        let written = &self.value().ty;
        if self.lends_a_place() {
            depth.is_outermost() || layers.hold_a_borrow(written, depth.inside(1))
        } else {
            layers.hold_a_borrow(written, depth.beneath(self.layers_removed()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Literal;
    use crate::source::{SourceId, Span};
    use crate::types::{ClosureKind, TypedExprKind, TypedLeaf};

    struct CallFixture;

    impl CallFixture {
        fn layers_removed_from(argument: Type, callee: Type) -> usize {
            let arguments = [TypedArgument {
                value: Self::typed(argument),
                borrow: Borrow::None,
            }];
            let call = PassedCall {
                callee: &Self::typed(callee),
                arguments: &arguments,
            };
            let passed = PassedArgument::in_call(call, 0).expect("the call has an argument");
            passed.layers_removed()
        }

        fn function_of(parameter: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![parameter], Box::new(Type::unit()))
        }

        fn typed(ty: Type) -> TypedExpr {
            TypedExpr {
                ty,
                span: Span::new(SourceId::new(0), 0..0),
                kind: TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(true))),
            }
        }
    }

    #[test]
    fn a_collapsed_argument_loses_the_layers_that_its_parameter_lacks() {
        let twice = Type::shared(Type::mutable(Type::str_ref()));
        let callee = CallFixture::function_of(Type::str_ref());
        assert_eq!(CallFixture::layers_removed_from(twice, callee), 2);
    }

    #[test]
    fn an_argument_of_the_type_of_its_parameter_loses_no_layer() {
        let callee = CallFixture::function_of(Type::str_ref());
        assert_eq!(CallFixture::layers_removed_from(Type::str_ref(), callee), 0);
    }

    #[test]
    fn an_argument_without_a_known_parameter_loses_every_layer() {
        let twice = Type::shared(Type::str_ref());
        assert_eq!(CallFixture::layers_removed_from(twice, Type::unit()), 2);
    }
}
