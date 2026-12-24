use std::rc::Rc;

use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use super::enclosing_function::EnclosingFunction;
use super::instantiated_call::InstantiatedCall;
use super::returned_closure::ReturnedClosure;
use super::shape_bindings::ShapeBindings;
use crate::ownership::closure_results::ClosureResults;
use crate::types::{
    DefinitionTable, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct CalledShapes<'p, 'd> {
    program: &'d TypedProgram,
    definitions: &'d DefinitionTable<'p>,
    results: ClosureResults<'d>,
    enclosing: EnclosingFunction<'p>,
}

impl<'p, 'd> CalledShapes<'p, 'd> {
    pub fn new(
        definitions: &'d DefinitionTable<'p>,
        results: ClosureResults<'d>,
        enclosing: EnclosingFunction<'p>,
    ) -> Self {
        Self {
            program: results.program(),
            definitions,
            results,
            enclosing,
        }
    }

    pub fn result_of(
        &self,
        callee: &TypedExpr,
        called: &ClosureShape<'p>,
        passed: &[ClosureShape<'p>],
    ) -> ClosureShape<'p> {
        if let TypedExprKind::Leaf(TypedLeaf::Rust(_)) = callee.kind {
            return Self::built_by_template(&callee.ty, passed);
        }
        match called.function() {
            Some(ClosureIdentity::NamedFunction(function))
                if self.enclosing.is_reached_by(*function, &callee.ty) =>
            {
                ClosureShape::Unknown
            }
            Some(ClosureIdentity::NamedFunction(function)) => (self.definitions)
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
        let Type::Function(_, parameters, result) = &definition.scheme.body else {
            return ClosureShape::Unknown;
        };
        let returned = ClosureShape::Function(self.returned(definition, instantiated, passed));
        if self.results.is_made_by(definition.binding) {
            return returned;
        }
        if result.holds_function() && !self.hides_functions_in_its_result(definition) {
            return ClosureShape::Unknown;
        }
        let mut bindings = ShapeBindings::new(returned);
        for (parameter, shape) in parameters.iter().zip(passed) {
            bindings.bind(parameter, shape);
        }
        bindings.instantiate(result)
    }

    fn built_by_template(template: &Type, passed: &[ClosureShape<'p>]) -> ClosureShape<'p> {
        let Type::Function(_, parameters, result) = template else {
            return ClosureShape::Unknown;
        };
        let Type::Named(owner, held) = result.as_ref() else {
            return ClosureShape::Unknown;
        };
        let parts = held.iter().map(|part| {
            (parameters.iter().zip(passed))
                .filter(|(parameter, _)| *parameter == part)
                .fold(ClosureShape::Unknown, |joined, (_, shape)| {
                    joined.joined(shape)
                })
        });
        ClosureShape::holder(*owner, parts.collect())
    }

    fn hides_functions_in_its_result(&self, definition: &TypedDefinition) -> bool {
        (definition.value.lambda_value()).is_some_and(|lambda| {
            !(lambda.params.iter()).any(|parameter| self.program.type_holds_borrow(&parameter.ty))
        })
    }

    fn returned(
        &self,
        definition: &TypedDefinition,
        instantiated: &Type,
        passed: &[ClosureShape<'p>],
    ) -> ClosureIdentity<'p> {
        ClosureIdentity::Returned(Rc::new(ReturnedClosure {
            function: definition.binding,
            type_arguments: InstantiatedCall::new(definition, instantiated).type_arguments(),
            passed: (passed.iter().enumerate())
                .map(|(position, shape)| {
                    let function = shape.function().cloned();
                    function.filter(|_| self.keeps_type_of(definition, position))
                })
                .collect(),
        }))
    }

    fn keeps_type_of(&self, definition: &TypedDefinition, position: usize) -> bool {
        (definition.value.lambda_value())
            .and_then(|lambda| lambda.params.get(position))
            .is_some_and(|parameter| {
                !parameter.ty.is_reference()
                    && !(self.program.ownership.stored_function_parameters)
                        .contains(&parameter.binding)
            })
    }
}
