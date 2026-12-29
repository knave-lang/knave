use rustc_hash::FxHashSet;

use super::borrow_edit::BorrowEdit;
use super::function_uses::{FunctionUse, FunctionUses};
use super::held_function::HeldFunction;
use super::written_function_types::WrittenFunctionTypes;
use crate::types::TypedProgram;

pub struct BorrowedCalls<'p> {
    uses: FunctionUses<'p>,
    written: WrittenFunctionTypes<'p>,
}

impl<'p> BorrowedCalls<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            uses: FunctionUses::of(program),
            written: WrittenFunctionTypes::of(program),
        }
    }

    pub fn take_only_the_lent_value(
        &self,
        edit: &BorrowEdit<'_>,
        mut pending: Vec<HeldFunction>,
    ) -> bool {
        let mut followed = FxHashSet::default();
        while let Some(held) = pending.pop() {
            if followed.contains(&held) {
                continue;
            }
            if !self.accept(&held, edit) {
                return false;
            }
            let Some(passed_on) = self.passed_on(&held, edit) else {
                return false;
            };
            pending.extend(passed_on);
            followed.insert(held);
        }
        true
    }

    fn accept(&self, held: &HeldFunction, edit: &BorrowEdit<'_>) -> bool {
        self.written.allow(held.taker, edit.borrow)
            && (self.uses.of_function(held.taker.function).iter()).all(|usage| match usage {
                FunctionUse::Called(arguments) => held.is_given_a_lent_value(arguments),
                FunctionUse::Passed(..) => true,
                FunctionUse::Kept => false,
            })
    }

    fn passed_on(&self, held: &HeldFunction, edit: &BorrowEdit<'_>) -> Option<Vec<HeldFunction>> {
        (self.uses.of_function(held.taker.function).iter())
            .filter_map(|usage| match usage {
                FunctionUse::Passed(place, arguments) => Some((*place, *arguments)),
                FunctionUse::Called(_) | FunctionUse::Kept => None,
            })
            .map(|(place, arguments)| edit.passed_on(held, place, arguments))
            .collect()
    }
}
