use std::cell::OnceCell;
use std::rc::Rc;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::body_walks::BodyWalks;
use super::borrow_holding_types::BorrowHoldingTypes;
use super::divided_values::DividedValues;
use super::finished_body::FinishedBody;
use super::kept_reads::KeptReads;
use super::loan_rules::LoanRules;
use super::whole_values::WholeValues;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TypedLambda, TypedProgram};

pub struct BodyLoans<'p> {
    ties: Rc<ResultTies<'p>>,
    divided: LoanRules<'p>,
    whole: OnceCell<LoanRules<'p>>,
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
            whole: OnceCell::new(),
        }
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        self.divided.borrow_holding_types()
    }

    pub fn facts<'w>(&'w self, lambda: &'w TypedLambda) -> BodyFacts<'w> {
        let body = BodyWalk::new(&self.divided).finished(lambda);
        if !body.may_lose_a_loan() {
            return body.facts();
        }
        let lenders = body.lost_lenders();
        if lenders.is_empty() {
            return body.facts();
        }
        BodyWalks::new(body, self.whole(lambda), lenders).restored()
    }

    fn whole<'w>(&'w self, lambda: &'w TypedLambda) -> FinishedBody<'w> {
        let rules = self.whole.get_or_init(|| {
            LoanRules::new(
                WholeValues::new(Rc::clone(&self.ties)),
                Rc::clone(&self.ties),
                KeptReads::new(self.ties.program(), EveryBorrowKept),
            )
        });
        BodyWalk::new(rules).finished(lambda)
    }
}
