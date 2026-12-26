use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::outer_captures::OuterCaptures;
use crate::types::{CopyRules, ReturnedValues, TypedLambda};

pub struct LentCaptures<'a> {
    values: &'a ReturnedValues<'a>,
    copy: &'a CopyRules<'a>,
}

impl<'a> LentCaptures<'a> {
    pub fn new(values: &'a ReturnedValues<'a>, copy: &'a CopyRules<'a>) -> Self {
        Self { values, copy }
    }

    pub fn leave_a_call_of(&self, closure: &TypedLambda) -> bool {
        let returned = self.values.closures(closure);
        if returned.is_empty() {
            return false;
        }
        let owned = LocalDefinitions::default().of(closure);
        let captures = OuterCaptures::new(&owned, self.copy);
        (returned.iter())
            .filter_map(|value| value.lambda_value())
            .any(|inner| !captures.are_all_copy_in(inner))
    }
}
