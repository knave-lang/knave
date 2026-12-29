use std::collections::BTreeSet;

use super::parameter_place::ParameterPlace;
use crate::core::BindingId;
use crate::ownership::named_callee::NamedCallee;
use crate::types::TypedArgument;

#[derive(PartialEq, Eq, Hash)]
pub struct HeldFunction {
    pub taker: ParameterPlace,
    pub lent: BTreeSet<BindingId>,
}

impl HeldFunction {
    pub fn is_given_a_lent_value(&self, arguments: &[TypedArgument]) -> bool {
        self.lent_positions(arguments)
            .any(|position| position == self.taker.position)
    }

    pub fn lent_positions<'s>(
        &'s self,
        arguments: &'s [TypedArgument],
    ) -> impl Iterator<Item = usize> + 's {
        (arguments.iter().enumerate())
            .filter(|(_, argument)| {
                NamedCallee::of(&argument.value).is_some_and(|local| self.lent.contains(&local))
            })
            .map(|(position, _)| position)
    }
}
