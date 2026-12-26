use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::function_value::FunctionParts;
use crate::ownership::regions::{BorrowCarriers, ResultHeldParameters};
use crate::types::{DefinitionTable, Pipelines, Type, TypedDefinition, TypedLambda, TypedProgram};

pub(super) struct ReleasedParameters {
    by_function: FxHashMap<BindingId, FxHashSet<usize>>,
}

impl ReleasedParameters {
    pub(super) fn of(
        program: &TypedProgram,
        function_params: &FxHashMap<BindingId, Vec<Type>>,
    ) -> Self {
        let releasing = Self::releasing(program, function_params);
        let by_function = if releasing.is_empty() {
            FxHashMap::default()
        } else {
            Self::released_by_each(program, releasing)
        };
        Self { by_function }
    }

    fn releasing<'p>(
        program: &'p TypedProgram,
        function_params: &FxHashMap<BindingId, Vec<Type>>,
    ) -> Vec<&'p TypedDefinition> {
        let pipelines = Pipelines::new(program.declarations.types().rust_types());
        let releases = |definition: &&TypedDefinition| {
            (function_params.get(&definition.binding)).is_some_and(|parameters| {
                Self::may_release(pipelines, parameters, &definition.value.ty)
            })
        };
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(releases)
            .collect()
    }

    fn released_by_each(
        program: &TypedProgram,
        releasing: Vec<&TypedDefinition>,
    ) -> FxHashMap<BindingId, FxHashSet<usize>> {
        let definitions = DefinitionTable::of(program);
        let carriers = BorrowCarriers::closures_and_their_holders(program);
        let held = ResultHeldParameters::new(carriers, &definitions);
        (releasing.into_iter())
            .filter_map(TypedDefinition::with_lambda)
            .map(|(definition, lambda)| (definition.binding, Self::released_by(&held, lambda)))
            .collect()
    }

    fn may_release(pipelines: Pipelines, parameters: &[Type], function: &Type) -> bool {
        let Type::Function(_, _, result) = function else {
            return false;
        };
        parameters.iter().any(Type::is_reference)
            && pipelines.may_hold_a_closure(result)
            && !pipelines.holds_an_iterator(result)
            && !pipelines.has_an_impl_parameter(parameters)
    }

    fn released_by(held: &ResultHeldParameters, lambda: &TypedLambda) -> FxHashSet<usize> {
        let held = held.of(lambda);
        (lambda.params.iter().enumerate())
            .filter(|(_, param)| !held.contains(&param.binding))
            .map(|(position, _)| position)
            .collect()
    }

    pub(super) fn may_leave_a_borrow_in_the_result_of(
        &self,
        function: &FunctionParts,
        program: &TypedProgram,
    ) -> bool {
        Pipelines::new(program.declarations.types().rust_types())
            .may_hold_a_closure(&function.result)
            && (function.parameters.iter().enumerate()).any(|(position, parameter)| {
                program.type_holds_borrow(parameter) && !self.releases(function.binding, position)
            })
    }

    fn releases(&self, function: BindingId, position: usize) -> bool {
        self.by_function
            .get(&function)
            .is_some_and(|released| released.contains(&position))
    }
}
