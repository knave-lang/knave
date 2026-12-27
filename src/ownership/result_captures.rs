use rustc_hash::FxHashMap;

use super::lambda_address::LambdaAddress;
use super::loans::OuterUses;
use super::returned_closures::{ClosuresReturnedBy, ReturnedClosures};
use crate::core::BindingId;
use crate::types::ClosureFacts;

pub struct ResultCaptures {
    captures: FxHashMap<LambdaAddress, Vec<BindingId>>,
}

impl ResultCaptures {
    pub fn of(returned: &ReturnedClosures<'_>, outer_uses: &OuterUses) -> Self {
        let captures = returned
            .iter()
            .filter_map(|closures| Self::captures_of(closures, outer_uses))
            .collect();
        Self { captures }
    }

    pub fn marked(&self) -> impl Iterator<Item = LambdaAddress> + '_ {
        self.captures.keys().copied()
    }

    pub fn write(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        if let Some(captures) = self.captures.get(&lambda) {
            facts.captures_mut().result_captures.clone_from(captures);
        }
    }

    fn captures_of(
        returned: &ClosuresReturnedBy<'_>,
        outer_uses: &OuterUses,
    ) -> Option<(LambdaAddress, Vec<BindingId>)> {
        let captures: Vec<BindingId> = returned
            .closures
            .iter()
            .filter_map(|value| value.lambda_value())
            .map(|closure| outer_uses.of(closure))
            .flat_map(|uses| {
                uses.iter()
                    .map(|used| used.place.root())
                    .collect::<Vec<_>>()
            })
            .collect();
        let returning = LambdaAddress::of(returned.returning.lambda());
        (!captures.is_empty()).then_some((returning, captures))
    }
}
