use rustc_hash::FxHashSet;

use crate::types::{GenericId, Type};

pub(super) struct ReachedVariables<'t> {
    parameters: &'t [Type],
    reached: FxHashSet<GenericId>,
}

impl<'t> ReachedVariables<'t> {
    pub(super) fn by_the_result_of(function: &'t Type) -> Self {
        let mut variables = Self {
            parameters: function.parameters().unwrap_or_default(),
            reached: (function.function_result()).map_or_else(FxHashSet::default, Self::within),
        };
        while variables.reach_through_functions() {}
        variables
    }

    pub(super) fn include_some_of(&self, position: usize) -> bool {
        (self.parameters.get(position))
            .is_some_and(|parameter| !Self::is_a_function(parameter) && self.are_within(parameter))
    }

    fn reach_through_functions(&mut self) -> bool {
        let given: Vec<GenericId> = (self.parameters.iter())
            .map(Type::referent)
            .filter(|function| {
                (function.function_result()).is_some_and(|result| self.are_within(result))
            })
            .flat_map(|function| function.parameters().unwrap_or_default())
            .flat_map(Self::within)
            .collect();
        let known = self.reached.len();
        self.reached.extend(given);
        self.reached.len() > known
    }

    fn are_within(&self, ty: &Type) -> bool {
        !self.reached.is_disjoint(&Self::within(ty))
    }

    fn is_a_function(parameter: &Type) -> bool {
        matches!(parameter.referent(), Type::Function(..))
    }

    fn within(ty: &Type) -> FxHashSet<GenericId> {
        match ty {
            Type::Generic(variable) => FxHashSet::from_iter([*variable]),
            _ => (ty.parts().into_iter()).flat_map(Self::within).collect(),
        }
    }
}
