mod inner_block;
mod lent_arm_names;
mod lent_captures;

use rustc_hash::FxHashMap;

use super::definitions::LocalDefinitions;
use super::lambda_address::LambdaAddress;
use super::loans::{BorrowHoldingTypes, KeptNames};
use super::outer_captures::OuterCaptures;
use super::returned_closures::{ClosuresReturnedBy, ReturnedClosures};
use crate::core::BindingId;
use crate::types::owners::PlainDrop;
use crate::types::{
    CaptureMode, ClosureFacts, CopyRules, ReturnedValues, TypedLambda, TypedProgram,
};
use inner_block::InnerBlock;
use lent_arm_names::LentArmNames;
use lent_captures::LentCaptures;

pub struct ReturnedLambdas {
    copied: FxHashMap<LambdaAddress, Vec<BindingId>>,
}

impl ReturnedLambdas {
    pub fn of(returned: &ReturnedClosures<'_>, program: &TypedProgram) -> Self {
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let mut definitions = LocalDefinitions::default();
        let mut lambdas = Self {
            copied: FxHashMap::default(),
        };
        let values = ReturnedValues::new(program);
        let lent = LentCaptures::new(&values, &copy);
        let borrow_holding = BorrowHoldingTypes::new(program);
        let plain_drop = PlainDrop::new(program);
        let kept = KeptNames::new(program, &plain_drop, &borrow_holding);
        let lent_names = LentArmNames::new(program, &copy, kept);
        for control in returned.nesting().controls_around_kept_closures() {
            for inner in InnerBlock::each_with_leaving_closures(control, &values) {
                let owned = inner.owned(&mut definitions);
                let taking = (inner.closures_over_its_locals())
                    .filter(|closure| !lent.leave_a_call_of(closure))
                    .filter(|closure| !lent_names.leave_a_call_of(closure, &inner));
                lambdas.record_taking(taking, &OuterCaptures::new(&owned, &copy));
            }
        }
        for closures in returned.iter() {
            let owned = definitions.of(closures.returning.lambda());
            lambdas.record_copied(closures, &OuterCaptures::new(&owned, &copy));
        }
        lambdas
    }

    pub fn marked(&self) -> impl Iterator<Item = LambdaAddress> + '_ {
        self.copied.keys().copied()
    }

    pub fn copy(&self, closure: &TypedLambda, capture: BindingId) -> bool {
        (self.copied.get(&LambdaAddress::of(closure)))
            .is_some_and(|copied| copied.contains(&capture))
    }

    pub fn write(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        if let Some(copied) = self.copied.get(&lambda) {
            facts.capture_mode = CaptureMode::ByMove;
            facts.captures_mut().copied.clone_from(copied);
        }
    }

    fn record_taking<'p>(
        &mut self,
        closures: impl Iterator<Item = &'p TypedLambda>,
        outer: &OuterCaptures<'_>,
    ) {
        for closure in closures.filter(|closure| outer.may_be_copied_by(closure)) {
            let copied = outer.copied_by(closure);
            self.copied
                .entry(LambdaAddress::of(closure))
                .and_modify(|known| known.retain(|binding| copied.contains(binding)))
                .or_insert(copied);
        }
    }

    fn record_copied(&mut self, returned: &ClosuresReturnedBy<'_>, outer: &OuterCaptures<'_>) {
        let copying = returned
            .closures
            .iter()
            .filter_map(|value| Some((value.lambda_value()?, value.span)))
            .filter(|&(closure, made)| !returned.returning.reads_a_change_of(closure, made))
            .map(|(closure, _)| closure);
        self.record_taking(copying, outer);
    }
}
