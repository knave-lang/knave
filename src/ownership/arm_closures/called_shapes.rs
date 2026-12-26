use std::rc::Rc;

use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use super::constructor_call::ConstructorCall;
use super::enclosing_function::EnclosingFunction;
use super::instantiated_call::InstantiatedCall;
use super::parameter_shapes::ParameterShapes;
use super::returned_closure::ReturnedClosure;
use super::shape_bindings::ShapeBindings;
use super::stored_functions::StoredFunctions;
use super::template_call::TemplateCall;
use crate::core::BindingId;
use crate::ownership::closure_results::ClosureResults;
use crate::ownership::regions::UserRust;
use crate::ownership::slots::DeclaredSlots;
use crate::types::{
    StoringConstructor, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf,
};

pub struct CalledShapes<'p, 'd> {
    results: ClosureResults<'d>,
    parameters: &'d ParameterShapes<'p>,
    enclosing: EnclosingFunction<'p>,
}

impl<'p, 'd> CalledShapes<'p, 'd> {
    pub fn new(
        results: ClosureResults<'d>,
        parameters: &'d ParameterShapes<'p>,
        enclosing: EnclosingFunction<'p>,
    ) -> Self {
        Self {
            results,
            parameters,
            enclosing,
        }
    }

    pub fn named(&self, function: BindingId) -> ClosureIdentity<'p> {
        if self.changes_a_parameter(function) {
            ClosureIdentity::ChangingFunction(function)
        } else {
            ClosureIdentity::NamedFunction(function)
        }
    }

    fn changes_a_parameter(&self, function: BindingId) -> bool {
        let modes = &self.results.program().ownership.parameter_modes;
        (self.results.definition(function))
            .and_then(|definition| definition.value.lambda_value())
            .is_some_and(|lambda| {
                (lambda.params.iter()).any(|parameter| modes.changes(parameter.binding))
            })
    }

    pub fn result_of(
        &self,
        callee: &TypedExpr,
        called: &ClosureShape<'p>,
        passed: &[ClosureShape<'p>],
    ) -> ClosureShape<'p> {
        match called.function() {
            Some(
                ClosureIdentity::NamedFunction(function)
                | ClosureIdentity::ChangingFunction(function),
            ) if self.enclosing.is_reached_by(*function, &callee.ty) => ClosureShape::Unknown,
            Some(
                ClosureIdentity::NamedFunction(function)
                | ClosureIdentity::ChangingFunction(function),
            ) => (self.results)
                .definition(*function)
                .map_or(ClosureShape::Unknown, |definition| {
                    self.result_of_definition(definition, &callee.ty, passed)
                }),
            Some(function) if function.gives_its_written_result() => {
                Self::written_result(&callee.ty)
            }
            _ => ClosureShape::Unknown,
        }
    }

    fn written_result(function: &Type) -> ClosureShape<'p> {
        match function.referent() {
            Type::Function(_, _, result) => ShapeBindings::shape_as_written(result),
            _ => ClosureShape::Unknown,
        }
    }

    fn result_of_definition(
        &self,
        definition: &TypedDefinition,
        instantiated: &Type,
        passed: &[ClosureShape<'p>],
    ) -> ClosureShape<'p> {
        let Some((parameters, result)) = self.signature_written_in_knave(definition) else {
            return ClosureShape::Unknown;
        };
        let returned = ClosureShape::Function(self.returned(definition, instantiated, passed));
        if self.results.is_made_by(definition.binding) {
            return returned;
        }
        if result.holds_function() && !self.hides_functions_in_its_result(definition) {
            return ClosureShape::Unknown;
        }
        if let TypedExprKind::Leaf(TypedLeaf::Rust(_)) = definition.value.kind {
            return TemplateCall::new(&definition.scheme.body, passed).result();
        }
        if let Some(constructor) = StoringConstructor::of(definition) {
            let stored = StoredFunctions::new(self.results.program(), returned);
            return ConstructorCall::new(constructor, parameters, stored)
                .built(&DeclaredSlots::new(self.results.program()), passed);
        }
        let mut bindings = ShapeBindings::new(returned);
        for (parameter, shape) in parameters.iter().zip(passed) {
            bindings.bind(parameter, shape);
        }
        bindings.instantiate(result)
    }

    fn signature_written_in_knave<'t>(
        &self,
        definition: &'t TypedDefinition,
    ) -> Option<(&'t [Type], &'t Type)> {
        match &definition.scheme.body {
            Type::Function(_, parameters, result)
                if !self.user_rust().writes_the_value_of(definition) =>
            {
                Some((parameters, result))
            }
            _ => None,
        }
    }

    fn hides_functions_in_its_result(&self, definition: &TypedDefinition) -> bool {
        (definition.value.lambda_value()).is_some_and(|lambda| {
            !(lambda.params.iter())
                .any(|parameter| self.results.program().type_holds_borrow(&parameter.ty))
        })
    }

    fn returned(
        &self,
        definition: &TypedDefinition,
        instantiated: &Type,
        passed: &[ClosureShape<'p>],
    ) -> ClosureIdentity<'p> {
        let functions = passed.iter().enumerate().map(|(position, shape)| {
            let function = shape.function().cloned();
            function.filter(|_| self.keeps_type_of(definition, position))
        });
        ClosureIdentity::Returned(Rc::new(ReturnedClosure::new(
            definition.binding,
            InstantiatedCall::new(definition, instantiated).type_arguments(self.user_rust()),
            functions.collect(),
        )))
    }

    fn user_rust(&self) -> UserRust<'d> {
        UserRust::of(self.results.program())
    }

    fn keeps_type_of(&self, definition: &TypedDefinition, position: usize) -> bool {
        (definition.value.lambda_value())
            .and_then(|lambda| lambda.params.get(position))
            .is_some_and(|parameter| self.parameters.keeps_the_passed_type(parameter))
    }
}
