use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::borrowed_parts::BorrowedParts;
use super::checked_body::CheckedBody;
use super::escaped_temporary::EscapedTemporary;
use super::layer_marks::LayerMarks;
use super::walk_rules::WalkRules;
use super::written_borrows::WrittenBorrows;
use crate::ownership::unpromoted_values::UnpromotedValues;
use crate::types::{Type, TypedProgram};

pub struct ReturnedTemporaries<'c> {
    rules: WalkRules<'c>,
    unpromoted: UnpromotedValues<'c>,
}

impl<'c> ReturnedTemporaries<'c> {
    pub fn new(program: &'c TypedProgram) -> Self {
        Self {
            rules: WalkRules::of_temporaries(program),
            unpromoted: UnpromotedValues::new(program),
        }
    }

    pub fn of(&self, body: &CheckedBody<'_>, recorded: &BodyFacts<'_>) -> Vec<EscapedTemporary> {
        let temporaries = body.dropped_temporaries(self.unpromoted);
        let drops_a_temporary =
            (recorded.temporaries()).any(|value| temporaries.lent_to_a_call(value).is_some());
        let Some(result) = self
            .result_that_can_hold_a_borrow(body)
            .filter(|_| drops_a_temporary)
        else {
            return Vec::new();
        };
        let parts = BorrowedParts::new(self.rules.loans());
        let written = WrittenBorrows::returned_by(body.lambda()).of_temporaries(&temporaries);
        let facts = BodyWalk::new(&self.rules).walk(body.lambda());
        (facts.origins().escapes().into_iter())
            .filter(|(layer, _)| LayerMarks::from(*layer).return_a_temporary())
            .filter_map(|(layer, loan)| {
                let value = temporaries.lent_to_a_call(loan.of_temporary()?)?;
                let escapes_every_call =
                    parts.are_moved(layer, result) || written.contains(&value.span());
                Some(EscapedTemporary {
                    value,
                    escapes_every_call,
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
