use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use super::returned_closure::ReturnedClosure;
use super::shape_bindings::ShapeBindings;
use crate::ownership::closure_results::ClosureResults;
use crate::types::{
    DefinitionTable, GenericId, SchemeBindings, Type, TypedDefinition, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
};

pub struct CalledShapes<'p, 'd> {
    program: &'p TypedProgram,
    definitions: &'d DefinitionTable<'p>,
    results: ClosureResults<'d>,
}

impl<'p, 'd> CalledShapes<'p, 'd> {
    pub fn new(
        program: &'p TypedProgram,
        definitions: &'d DefinitionTable<'p>,
        results: ClosureResults<'d>,
    ) -> Self {
        Self {
            program,
            definitions,
            results,
        }
    }

    pub fn result_of(&self, callee: &TypedExpr, passed: &[ClosureShape<'p>]) -> ClosureShape<'p> {
        if let TypedExprKind::Leaf(TypedLeaf::Rust(_)) = callee.kind {
            return Self::built_by_template(&callee.ty, passed);
        }
        let Some(definition) = self.definitions.called_definition(callee) else {
            return ClosureShape::Unknown;
        };
        let Type::Function(_, parameters, result) = &definition.scheme.body else {
            return ClosureShape::Unknown;
        };
        let returned = ClosureShape::Function(self.returned(definition, &callee.ty, passed));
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
            type_arguments: Self::type_arguments(definition, instantiated),
            passed: (passed.iter().enumerate())
                .map(|(position, shape)| {
                    let function = shape.function().cloned();
                    function.filter(|_| self.keeps_type_of(definition, position))
                })
                .collect(),
        }))
    }

    fn type_arguments(
        definition: &TypedDefinition,
        instantiated: &Type,
    ) -> FxHashMap<GenericId, Type> {
        (SchemeBindings::new(definition)
            .by_generic(instantiated)
            .into_iter())
        .filter(|(_, argument)| !argument.holds_function())
        .map(|(generic, argument)| (generic, argument.without_written_lifetimes()))
        .collect()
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
