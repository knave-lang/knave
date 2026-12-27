use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::function_value::FunctionParts;
use crate::ownership::regions::{BorrowCarriers, ResultHeldParameters};
use crate::types::{
    DefinitionTable, Pipelines, Type, TypeBorrows, TypeDeclarations, TypedDefinition, TypedLambda,
    TypedProgram,
};

pub(super) struct ReleasedParameters {
    by_closure_maker: FxHashMap<BindingId, FxHashSet<usize>>,
    returning_no_closure: FxHashSet<BindingId>,
}

impl ReleasedParameters {
    pub(super) fn of(
        program: &TypedProgram,
        function_params: &FxHashMap<BindingId, Vec<Type>>,
    ) -> Self {
        let pipelines = Pipelines::new(program.declarations.types().rust_types());
        let (closure_makers, others): (Vec<_>, Vec<_>) = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| Some((definition, Self::result_of(definition)?)))
            .partition(|(_, result)| pipelines.may_hold_a_closure(result));
        let releasing = (closure_makers.into_iter())
            .filter(|(maker, result)| {
                (function_params.get(&maker.binding))
                    .is_some_and(|parameters| Self::may_release(pipelines, parameters, result))
            })
            .map(|(maker, _)| maker)
            .collect();
        Self {
            by_closure_maker: Self::released_by_each(program, releasing),
            returning_no_closure: others.iter().map(|(other, _)| other.binding).collect(),
        }
    }

    fn result_of(definition: &TypedDefinition) -> Option<&Type> {
        match &definition.value.ty {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }

    fn may_release(pipelines: Pipelines, parameters: &[Type], result: &Type) -> bool {
        !pipelines.holds_an_iterator(result) && !pipelines.has_an_impl_parameter(parameters)
    }

    fn released_by_each(
        program: &TypedProgram,
        releasing: Vec<&TypedDefinition>,
    ) -> FxHashMap<BindingId, FxHashSet<usize>> {
        if releasing.is_empty() {
            return FxHashMap::default();
        }
        let definitions = DefinitionTable::of(program);
        let carriers = BorrowCarriers::closures_and_their_holders(program);
        let held = ResultHeldParameters::new(carriers, &definitions);
        (releasing.into_iter())
            .filter_map(TypedDefinition::with_lambda)
            .map(|(definition, lambda)| (definition.binding, Self::released_by(&held, lambda)))
            .collect()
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
        types: &TypeDeclarations,
    ) -> bool {
        Pipelines::new(types.rust_types()).may_hold_a_closure(function.result())
            && (function.parameters().iter().enumerate()).any(|(position, parameter)| {
                TypeBorrows::new(types).type_holds_borrow(parameter)
                    && !self.releases(function.binding(), position)
            })
    }

    fn releases(&self, function: BindingId, position: usize) -> bool {
        self.returning_no_closure.contains(&function)
            || (self.by_closure_maker.get(&function))
                .is_some_and(|released| released.contains(&position))
    }
}
