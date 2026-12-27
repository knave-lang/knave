use rustc_hash::FxHashMap;

use super::definitions::LocalDefinitions;
use super::lambda_address::LambdaAddress;
use super::loans::OuterUses;
use super::outer_captures::OuterCaptures;
use super::returned_closures::{ClosuresReturnedBy, ReturnedClosures};
use crate::core::BindingId;
use crate::types::{CaptureMode, ClosureFacts, CopyRules, TypedProgram};

pub struct ReturnedLambdas {
    copied: FxHashMap<LambdaAddress, Vec<BindingId>>,
}

impl ReturnedLambdas {
    pub fn of(
        returned: &ReturnedClosures<'_>,
        program: &TypedProgram,
        outer_uses: &OuterUses,
    ) -> Self {
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let mut definitions = LocalDefinitions::default();
        let mut lambdas = Self {
            copied: FxHashMap::default(),
        };
        for closures in returned.iter() {
            let owned = definitions.of(closures.returning.lambda());
            lambdas.record_copied(closures, &OuterCaptures::new(&owned, &copy, outer_uses));
        }
        lambdas
    }

    pub fn marked(&self) -> impl Iterator<Item = LambdaAddress> + '_ {
        self.copied.keys().copied()
    }

    pub fn write(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        if let Some(copied) = self.copied.get(&lambda) {
            facts.capture_mode = CaptureMode::ByMove;
            facts.captures_mut().copied.clone_from(copied);
        }
    }

    fn record_copied(&mut self, returned: &ClosuresReturnedBy<'_>, outer: &OuterCaptures<'_>) {
        let later_reads = returned.returning.later_change_reads(outer.outer_uses());
        let copying = returned
            .closures
            .iter()
            .filter_map(|value| Some((value.lambda_value()?, value.span)))
            .filter(|&(closure, made)| {
                (later_reads.as_ref()).is_none_or(|reads| !reads.reads_a_change_of(closure, made))
            })
            .map(|(closure, _)| closure)
            .filter(|closure| outer.may_be_copied_by(closure));
        for closure in copying {
            self.copied
                .insert(LambdaAddress::of(closure), outer.copied_by(closure));
        }
    }
}
