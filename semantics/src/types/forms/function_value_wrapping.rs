use super::{
    BoxedTypes, FunctionValueWrappers, FunctionValues, LiteralDefaultNotes, LocalScope,
    ReferenceLayers, ReportedErrors, TypeFitting, UnknownResolution,
};
use crate::core::{BindingId, PrimitiveType};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::access::FormContext;
use crate::types::expectation::Expectation;
use crate::types::passing::ParameterSlot;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) struct FunctionValueWrapping<'c, C> {
    context: &'c mut C,
}

#[derive(Clone, Copy)]
struct FunctionValue {
    binding: BindingId,
    span: Span,
}

impl<'c, C> FunctionValueWrapping<'c, C>
where
    C: UnknownResolution
        + BoxedTypes
        + ReportedErrors
        + ReferenceLayers
        + LiteralDefaultNotes
        + FunctionValueWrappers
        + LocalScope
        + TypeFitting,
{
    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(in crate::types) fn wrap_function_value(
        &mut self,
        parameter: &Type,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = &value.kind else {
            return Ok(value);
        };
        let binding = *binding;
        let (Type::Function(_, expected, expected_result), Type::Function(_, found, found_result)) = (
            self.context.resolve(parameter),
            self.context.resolve(&value.ty),
        ) else {
            return Ok(value);
        };
        if expected.len() != found.len() || !Self::needs_wrapper(&expected, &found) {
            return Ok(value);
        }
        let function = FunctionValue {
            binding,
            span: value.span,
        };
        self.give_items_to_parameters(function, &expected, &found)?;
        let mut wrapped = self.context.prepare_wrapper(&expected, value, binding);
        for (argument, found) in wrapped.arguments.iter_mut().zip(&found) {
            argument.borrow = Self::borrow_for(&argument.value.ty, found);
        }
        for param in &wrapped.params {
            (self.context).bind_local(param.binding, param.ty.clone(), WrittenExtent::Nowhere);
        }
        self.context.fit(
            Expectation::plain(expected_result.as_ref()),
            found_result.as_ref(),
            wrapped.span(),
        )?;
        Ok(wrapped.finish(&expected_result, &found_result))
    }

    fn needs_wrapper(expected: &[Type], found: &[Type]) -> bool {
        expected.iter().zip(found).any(|(expected, found)| {
            expected.is_reference() && !found.is_reference()
                || Self::borrow_for(expected, found) == Borrow::Shared
        })
    }

    fn borrow_for(expected: &Type, found: &Type) -> Borrow {
        let lends_text = *expected == Type::Primitive(PrimitiveType::Str)
            && found.without_written_lifetimes() == Type::str_ref();
        if lends_text {
            Borrow::Shared
        } else {
            Borrow::None
        }
    }

    fn give_items_to_parameters(
        &mut self,
        function: FunctionValue,
        expected: &[Type],
        found: &[Type],
    ) -> Result<(), Diagnostic> {
        if self.context.follows_reported_error(function.binding) {
            return Ok(());
        }
        for (position, (expected, found)) in expected.iter().zip(found).enumerate() {
            if !found.is_reference() {
                let item = self.context.referent(expected);
                self.context
                    .fit(Expectation::plain(&item), found, function.span)
                    .map_err(|diagnostic| {
                        self.context.note_literal_default(
                            ParameterSlot {
                                function: function.binding,
                                position,
                            },
                            diagnostic,
                        )
                    })?;
            }
        }
        Ok(())
    }

    pub(in crate::types) fn contains_box_object(&self, ty: &Type) -> bool {
        match self.context.resolve(ty) {
            Type::TraitObject(_) => true,
            resolved if self.context.is_box(&resolved) => {
                self.context.boxed_object(&resolved).is_some()
            }
            Type::Named(_, arguments) => arguments
                .iter()
                .any(|argument| self.contains_box_object(argument)),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.contains_box_object(&inner),
            Type::Function(_, parameters, result) => {
                self.function_contains_box_object(&parameters, &result)
            }
            Type::Var(_) | Type::Generic(_) | Type::Primitive(_) => false,
        }
    }

    fn function_contains_box_object(&self, parameters: &[Type], result: &Type) -> bool {
        parameters
            .iter()
            .any(|parameter| self.contains_box_object(parameter))
            || self.contains_box_object(result)
    }
}

impl<C: FormContext> FunctionValues for C {
    fn contains_box_object(&mut self, ty: &Type) -> bool {
        FunctionValueWrapping::new(self).contains_box_object(ty)
    }

    fn wrap_function_value(
        &mut self,
        parameter: &Type,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        FunctionValueWrapping::new(self).wrap_function_value(parameter, value)
    }
}

#[cfg(test)]
mod tests {
    use super::FunctionValueWrapping;
    use crate::core::{BindingArena, BindingId, ClosureKind, Literal};
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::expectation::Expectation;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        BoxedTypes, FunctionValueWrappers, LiteralDefaultNotes, LocalScope, ReferenceLayers,
        ReportedErrors, TypeFitting, UnknownResolution,
    };
    use crate::types::named_functions::{FunctionValueWrapper, PreparedFunctionValue};
    use crate::types::passing::ParameterSlot;
    use crate::types::problems::TypeProblems;
    use crate::types::ty::{Type, TypeVar};
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::written_parameters::WrittenExtent;

    #[derive(Default)]
    struct WrappingFixture {
        bindings: BindingArena,
        follows_reported_error: bool,
        refused_fit: Option<Type>,
        fits: Vec<(Type, Type)>,
        bound_locals: Vec<BindingId>,
    }

    impl WrappingFixture {
        const BOX: BindingId = BindingId::from_index(0);
        const SHAPE: BindingId = BindingId::from_index(1);
        const POINT: BindingId = BindingId::from_index(2);
        const LINE: BindingId = BindingId::from_index(3);
        const FUNCTION: BindingId = BindingId::from_index(4);

        fn refusing(refused_fit: Type) -> Self {
            Self {
                refused_fit: Some(refused_fit),
                ..Self::default()
            }
        }

        fn contains_box_object(&mut self, ty: &Type) -> bool {
            FunctionValueWrapping::new(self).contains_box_object(ty)
        }

        fn wrap(&mut self, parameter: &Type, value: TypedExpr) -> Result<TypedExpr, Diagnostic> {
            FunctionValueWrapping::new(self).wrap_function_value(parameter, value)
        }

        fn wrap_global(&mut self, parameter: &Type, found: Type) -> Result<TypedExpr, Diagnostic> {
            self.wrap(parameter, Self::global(found))
        }

        fn global(ty: Type) -> TypedExpr {
            TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Global(Self::FUNCTION, None)),
                ty,
                span: FormFixtures::span(),
            }
        }

        fn function(parameters: Vec<Type>, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, parameters, Box::new(result))
        }

        fn boxed(content: Type) -> Type {
            Type::Named(Self::BOX, vec![content])
        }

        fn shape() -> Type {
            Type::TraitObject(Self::SHAPE)
        }

        fn point() -> Type {
            Type::Named(Self::POINT, Vec::new())
        }

        fn line() -> Type {
            Type::Named(Self::LINE, Vec::new())
        }

        fn is_wrapped(value: &TypedExpr) -> bool {
            matches!(value.kind, TypedExprKind::Fn(_))
        }
    }

    impl UnknownResolution for WrappingFixture {
        fn resolve(&self, value: &Type) -> Type {
            value.clone()
        }
    }

    impl BoxedTypes for WrappingFixture {
        fn is_box(&self, ty: &Type) -> bool {
            matches!(ty, Type::Named(binding, arguments) if *binding == Self::BOX && arguments.len() == 1)
        }

        fn boxed_object(&self, ty: &Type) -> Option<BindingId> {
            match ty {
                Type::Named(binding, arguments) if *binding == Self::BOX => {
                    match arguments.as_slice() {
                        [Type::TraitObject(object)] => Some(*object),
                        _ => None,
                    }
                }
                _ => None,
            }
        }
    }

    impl ReportedErrors for WrappingFixture {
        fn follows_reported_error(&self, _function: BindingId) -> bool {
            self.follows_reported_error
        }
    }

    impl ReferenceLayers for WrappingFixture {
        fn referent(&self, ty: &Type) -> Type {
            ty.innermost_referent().clone()
        }
    }

    impl LiteralDefaultNotes for WrappingFixture {
        fn note_literal_default(
            &mut self,
            slot: ParameterSlot,
            diagnostic: Diagnostic,
        ) -> Diagnostic {
            diagnostic.with_note(format!("position {}", slot.position))
        }
    }

    impl FunctionValueWrappers for WrappingFixture {
        fn prepare_wrapper(
            &mut self,
            expected_parameters: &[Type],
            value: TypedExpr,
            function: BindingId,
        ) -> PreparedFunctionValue {
            FunctionValueWrapper::new(&mut self.bindings).prepare(
                expected_parameters,
                value,
                function,
            )
        }
    }

    impl LocalScope for WrappingFixture {
        fn bind_local(&mut self, binding: BindingId, _ty: Type, _extent: WrittenExtent) {
            self.bound_locals.push(binding);
        }
    }

    impl TypeFitting for WrappingFixture {
        fn fit(
            &mut self,
            expectation: Expectation,
            found: &Type,
            span: Span,
        ) -> Result<(), Diagnostic> {
            self.fits
                .push((expectation.expected.clone(), found.clone()));
            if self.refused_fit.as_ref() == Some(expectation.expected) {
                return Err(TypeProblems::infinite(span));
            }
            Ok(())
        }
    }

    #[test]
    fn a_trait_object_is_a_box_object() {
        assert!(WrappingFixture::default().contains_box_object(&WrappingFixture::shape()));
    }

    #[test]
    fn a_boxed_trait_object_is_a_box_object() {
        let boxed = WrappingFixture::boxed(WrappingFixture::shape());
        assert!(WrappingFixture::default().contains_box_object(&boxed));
    }

    #[test]
    fn a_boxed_plain_value_holds_no_box_object() {
        let boxed = WrappingFixture::boxed(WrappingFixture::point());
        assert!(!WrappingFixture::default().contains_box_object(&boxed));
    }

    #[test]
    fn a_box_of_a_boxed_object_is_not_searched_inside() {
        let boxed = WrappingFixture::boxed(WrappingFixture::boxed(WrappingFixture::shape()));
        assert!(!WrappingFixture::default().contains_box_object(&boxed));
    }

    #[test]
    fn a_type_argument_can_hold_a_box_object() {
        let holder = Type::Named(WrappingFixture::POINT, vec![WrappingFixture::shape()]);
        assert!(WrappingFixture::default().contains_box_object(&holder));
    }

    #[test]
    fn a_reference_can_hold_a_box_object() {
        let shared = Type::shared(WrappingFixture::shape());
        assert!(WrappingFixture::default().contains_box_object(&shared));
    }

    #[test]
    fn a_function_parameter_can_hold_a_box_object() {
        let function = WrappingFixture::function(vec![WrappingFixture::shape()], Type::bool());
        assert!(WrappingFixture::default().contains_box_object(&function));
    }

    #[test]
    fn a_function_result_alone_can_hold_a_box_object() {
        let function = WrappingFixture::function(vec![Type::bool()], WrappingFixture::shape());
        assert!(WrappingFixture::default().contains_box_object(&function));
    }

    #[test]
    fn a_function_of_plain_values_holds_no_box_object() {
        let function = WrappingFixture::function(vec![Type::bool()], Type::bool());
        assert!(!WrappingFixture::default().contains_box_object(&function));
    }

    #[test]
    fn unknowns_and_primitives_hold_no_box_object() {
        let mut fixture = WrappingFixture::default();
        assert!(!fixture.contains_box_object(&Type::Var(TypeVar::new(0))));
        assert!(!fixture.contains_box_object(&Type::bool()));
    }

    #[test]
    fn a_value_that_names_no_function_is_not_wrapped() {
        let parameter =
            WrappingFixture::function(vec![Type::shared(WrappingFixture::point())], Type::bool());
        let value = FormFixtures::typed_leaf(
            Literal::Bool(true),
            WrappingFixture::function(vec![WrappingFixture::point()], Type::bool()),
        );
        let typed = WrappingFixture::default().wrap(&parameter, value).unwrap();
        assert!(!WrappingFixture::is_wrapped(&typed));
    }

    #[test]
    fn an_owned_parameter_passed_where_a_borrow_is_expected_is_wrapped() {
        let mut fixture = WrappingFixture::default();
        let parameter =
            WrappingFixture::function(vec![Type::shared(WrappingFixture::point())], Type::bool());
        let found = WrappingFixture::function(vec![WrappingFixture::point()], Type::bool());
        let typed = fixture.wrap_global(&parameter, found).unwrap();
        assert!(WrappingFixture::is_wrapped(&typed));
        assert_eq!(fixture.bound_locals.len(), 1);
        assert_eq!(
            fixture.fits,
            vec![
                (WrappingFixture::point(), WrappingFixture::point()),
                (Type::bool(), Type::bool()),
            ]
        );
    }

    #[test]
    fn a_function_of_another_arity_is_not_wrapped() {
        let parameter = WrappingFixture::function(
            vec![Type::shared(WrappingFixture::point()), Type::bool()],
            Type::bool(),
        );
        let found = WrappingFixture::function(vec![WrappingFixture::point()], Type::bool());
        let typed = WrappingFixture::default()
            .wrap_global(&parameter, found)
            .unwrap();
        assert!(!WrappingFixture::is_wrapped(&typed));
    }

    #[test]
    fn a_function_that_already_borrows_is_not_wrapped() {
        let shared = Type::shared(WrappingFixture::point());
        let parameter = WrappingFixture::function(vec![shared.clone()], Type::bool());
        let found = WrappingFixture::function(vec![shared], Type::bool());
        let typed = WrappingFixture::default()
            .wrap_global(&parameter, found)
            .unwrap();
        assert!(!WrappingFixture::is_wrapped(&typed));
    }

    #[test]
    fn a_function_expected_to_own_is_not_wrapped() {
        let point = WrappingFixture::point();
        let parameter = WrappingFixture::function(vec![point.clone()], Type::bool());
        let found = WrappingFixture::function(vec![point], Type::bool());
        let typed = WrappingFixture::default()
            .wrap_global(&parameter, found)
            .unwrap();
        assert!(!WrappingFixture::is_wrapped(&typed));
    }

    #[test]
    fn only_owned_parameters_take_the_expected_item() {
        let mut fixture = WrappingFixture::default();
        let shared_line = Type::shared(WrappingFixture::line());
        let parameter = WrappingFixture::function(
            vec![Type::shared(WrappingFixture::point()), shared_line.clone()],
            Type::bool(),
        );
        let found =
            WrappingFixture::function(vec![WrappingFixture::point(), shared_line], Type::bool());
        fixture.wrap_global(&parameter, found).unwrap();
        assert_eq!(
            fixture.fits,
            vec![
                (WrappingFixture::point(), WrappingFixture::point()),
                (Type::bool(), Type::bool()),
            ]
        );
    }

    #[test]
    fn a_function_after_a_reported_error_skips_its_items() {
        let mut fixture = WrappingFixture {
            follows_reported_error: true,
            ..WrappingFixture::default()
        };
        let parameter =
            WrappingFixture::function(vec![Type::shared(WrappingFixture::point())], Type::bool());
        let found = WrappingFixture::function(vec![WrappingFixture::point()], Type::bool());
        fixture.wrap_global(&parameter, found).unwrap();
        assert_eq!(fixture.fits, vec![(Type::bool(), Type::bool())]);
    }

    #[test]
    fn a_refused_item_notes_its_position() {
        let mut fixture = WrappingFixture::refusing(WrappingFixture::point());
        let parameter = WrappingFixture::function(
            vec![Type::bool(), Type::shared(WrappingFixture::point())],
            Type::bool(),
        );
        let found =
            WrappingFixture::function(vec![Type::bool(), WrappingFixture::line()], Type::bool());
        let error = fixture.wrap_global(&parameter, found).unwrap_err();
        assert_eq!(error.notes(), ["position 1"]);
    }

    #[test]
    fn a_refused_result_is_an_error() {
        let mut fixture = WrappingFixture::refusing(WrappingFixture::line());
        let parameter = WrappingFixture::function(
            vec![Type::shared(WrappingFixture::point())],
            WrappingFixture::line(),
        );
        let found =
            WrappingFixture::function(vec![WrappingFixture::point()], WrappingFixture::point());
        assert!(fixture.wrap_global(&parameter, found).is_err());
    }
}
