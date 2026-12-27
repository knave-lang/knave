use std::cell::OnceCell;
use std::rc::Rc;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::divided_values::DividedValues;
use super::finished_body::FinishedBody;
use super::kept_reads::KeptReads;
use super::loan_rules::LoanRules;
use super::lost_lenders::LostLenders;
use super::undivided_body::UndividedBody;
use super::whole_values::WholeValues;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TypedLambda, TypedProgram};

pub struct BodyLoans<'p> {
    ties: Rc<ResultTies<'p>>,
    divided: LoanRules<'p>,
    undivided: OnceCell<LoanRules<'p>>,
}

impl<'p> BodyLoans<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        let ties = Rc::new(ResultTies::new(program));
        Self {
            divided: LoanRules::new(
                DividedValues::new(Rc::clone(&ties)),
                Rc::clone(&ties),
                KeptReads::new(program, EveryBorrowKept),
            ),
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
        let rules = self.undivided.get_or_init(|| {
            LoanRules::new(
                WholeValues::new(Rc::clone(&self.ties)),
                Rc::clone(&self.ties),
                KeptReads::new(self.ties.program(), EveryBorrowKept),
            )
        });
        BodyWalk::new(rules).finished(lambda)
    }
}
