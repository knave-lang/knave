use rustc_hash::FxHashMap;

use super::lambda_address::LambdaAddress;
use super::loans::CaptureUses;
use super::returned_closures::{ClosuresReturnedBy, ReturnedClosures};
use super::returned_lambdas::ReturnedLambdas;
use crate::core::BindingId;
use crate::types::{CapturesOfResults, ClosureFacts, TypedLambda};

pub struct ResultCaptures {
    captures: FxHashMap<LambdaAddress, CapturesOfResults>,
}

impl ResultCaptures {
    pub fn of(returned: &ReturnedClosures<'_>, moves: &ReturnedLambdas) -> Self {
        let captures = (returned.iter())
            .filter_map(|closures| Self::captures_of(closures, moves))
            .collect();
        Self { captures }
    }

    pub fn marked(&self) -> impl Iterator<Item = LambdaAddress> + '_ {
        self.captures.keys().copied()
    }

    pub fn write(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        if let Some(captures) = self.captures.get(&lambda) {
            facts.captures_mut().of_results.clone_from(captures);
        }
    }

    fn captures_of(
        returned: &ClosuresReturnedBy<'_>,
        moves: &ReturnedLambdas,
    ) -> Option<(LambdaAddress, CapturesOfResults)> {
        let closures = returned.closures.iter();
        let (copied, borrowed): (Vec<_>, Vec<_>) = closures
            .filter_map(|value| value.lambda_value())
            .flat_map(|closure| Self::captured_by(closure, moves))
            .partition(|(_, is_copied)| *is_copied);
        let borrowed = Self::bindings(borrowed);
        let mut copied = Self::bindings(copied);
        let all: Vec<BindingId> = borrowed.iter().chain(&copied).copied().collect();
        copied.retain(|capture| !borrowed.contains(capture));
        let returning = LambdaAddress::of(returned.returning.lambda());
        (!all.is_empty()).then_some((returning, CapturesOfResults { all, copied }))
    }

    fn captured_by<'l>(
        closure: &'l TypedLambda,
        moves: &'l ReturnedLambdas,
    ) -> impl Iterator<Item = (BindingId, bool)> + 'l {
        (CaptureUses::in_body_of(closure).into_iter())
            .map(|captured| captured.place.root())
            .map(|capture| (capture, moves.copy(closure, capture)))
    }

    fn bindings(captures: Vec<(BindingId, bool)>) -> Vec<BindingId> {
        captures.into_iter().map(|(binding, _)| binding).collect()
    }
}
