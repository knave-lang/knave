use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::borrowed_parts::BorrowedParts;
use super::checked_body::CheckedBody;
use super::escaped_temporary::EscapedTemporary;
use super::layer_marks::LayerMarks;
use super::walk_rules::WalkRules;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::Type;

pub struct ReturnedTemporaries<'c> {
    pub rules: WalkRules<'c>,
    pub constants: PromotedConstants<'c>,
}

impl ReturnedTemporaries<'_> {
    pub fn of(&self, body: &CheckedBody<'_>, recorded: &BodyFacts<'_>) -> Vec<EscapedTemporary> {
        let temporaries = body.dropped_temporaries(self.constants);
        let drops_a_temporary =
            (recorded.temporaries()).any(|value| temporaries.lent_to_a_call(value).is_some());
        let Some(result) = self
            .result_that_can_hold_a_borrow(body)
            .filter(|_| drops_a_temporary)
        else {
            return Vec::new();
        };
        let parts = BorrowedParts::new(self.rules.loans().shapes());
        let facts = BodyWalk::new(&self.rules).walk(body.lambda());
        (facts.origins().escapes().into_iter())
            .filter(|(layer, _)| LayerMarks::from(*layer).return_a_temporary())
            .filter_map(|(layer, loan)| {
                Some(EscapedTemporary {
                    value: temporaries.lent_to_a_call(loan.of_temporary()?)?,
                    has_a_known_type: parts.have_known_types(layer, result),
                })
            })
            .collect()
    }

    fn result_that_can_hold_a_borrow<'b>(&self, body: &'b CheckedBody<'_>) -> Option<&'b Type> {
        let types = self.rules.loans().borrow_holding_types();
        (body.lambda().body.tail())
            .map(|result| &result.ty)
            .filter(|result| types.include(result))
    }
}
