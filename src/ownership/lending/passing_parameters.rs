use rustc_hash::FxHashSet;

use super::lent_parameters::LentParameters;
use super::passed_root::PassedRoot;
use crate::core::BindingId;

pub struct PassingParameters;

impl PassingParameters {
    pub fn up_to(parameters: &LentParameters<'_>, lent: BindingId) -> FxHashSet<BindingId> {
        let mut reached = FxHashSet::from_iter([lent]);
        let mut pending = vec![lent];
        while let Some(parameter) = pending.pop() {
            let passing = Self::passed_to(parameters, parameter);
            pending.extend(passing.filter(|passed| reached.insert(*passed)));
        }
        reached
    }

    fn passed_to<'s>(
        parameters: &'s LentParameters<'_>,
        parameter: BindingId,
    ) -> impl Iterator<Item = BindingId> + 's {
        (parameters.place(parameter).into_iter())
            .flat_map(|place| {
                (parameters.calls_of(place.function).iter())
                    .filter_map(move |arguments| arguments.get(place.position))
            })
            .filter_map(|argument| PassedRoot::of(&argument.value))
            .filter(|root| parameters.place(*root).is_some())
    }
}
