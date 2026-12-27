use std::cell::OnceCell;
use std::rc::Rc;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::finished_body::FinishedBody;
use super::loan_rules::LoanRules;
use super::lost_lenders::LostLenders;
use super::undivided_body::UndividedBody;
use super::undivided_ties::UndividedTies;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::loan_slots::{FieldReads, PartLinks, TypeSlots};
use crate::ownership::result_ties::ResultTies;
use crate::types::{TypedLambda, TypedProgram};

pub struct BodyLoans<'p> {
    program: &'p TypedProgram,
    ties: Rc<ResultTies<'p>>,
    divided: LoanRules<'p>,
    undivided: OnceCell<LoanRules<'p>>,
}

impl<'p> BodyLoans<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        let ties = Rc::new(ResultTies::new(program));
        Self {
            program,
            divided: LoanRules::new(FieldReads::new(program), Rc::clone(&ties), EveryBorrowKept),
            ties,
            undivided: OnceCell::new(),
        }
    }

    pub fn facts<'w>(&'w self, lambda: &'w TypedLambda) -> BodyFacts<'w> {
        let body = BodyWalk::new(&self.divided).finished(lambda);
        if !body.may_lose_a_loan() {
            return BodyFacts::from(body);
        }
        let lost = LostLenders::from(&body);
        if lost.is_empty() {
            return BodyFacts::from(body);
        }
        BodyFacts::from(UndividedBody::new(self.undivided(lambda), lost).restore_loans_of(body))
    }

    fn undivided<'w>(&'w self, lambda: &'w TypedLambda) -> FinishedBody<'w> {
        let rules: &LoanRules<'_> = self.undivided.get_or_init(|| {
            let ties = UndividedTies::from(Rc::clone(&self.ties));
            let parts = PartLinks::new(self.program, TypeSlots::undivided(self.program));
            LoanRules::new(FieldReads::from(parts), ties, EveryBorrowKept)
        });
        BodyWalk::new(rules).finished(lambda)
    }
}
