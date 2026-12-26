use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::checked_body::CheckedBody;
use super::layer_marks::LayerMarks;
use super::walk_rules::WalkRules;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::promoted_constants::PromotedConstants;

pub struct ReturnedTemporaries<'c> {
    pub rules: WalkRules<'c>,
    pub constants: PromotedConstants<'c>,
}

impl ReturnedTemporaries<'_> {
    pub fn of(&self, body: &CheckedBody<'_>, recorded: &BodyFacts<'_>) -> Vec<DroppedValue> {
        let temporaries = body.dropped_temporaries(self.constants);
        let drops_a_temporary =
            (recorded.temporaries()).any(|value| temporaries.lent_to_a_call(value).is_some());
        if !drops_a_temporary || !self.can_hold_a_borrow_in_the_result_of(body) {
            return Vec::new();
        }
        let facts = BodyWalk::new(&self.rules).walk(body.lambda());
        (facts.origins().escapes().into_iter())
            .filter(|(layer, _)| LayerMarks::from(*layer).return_a_temporary())
            .filter_map(|(_, loan)| temporaries.lent_to_a_call(loan.of_temporary()?))
            .collect()
    }

    fn can_hold_a_borrow_in_the_result_of(&self, body: &CheckedBody<'_>) -> bool {
        let types = self.rules.loans().borrow_holding_types();
        (body.lambda().body.tail()).is_some_and(|result| types.include(&result.ty))
    }
}
