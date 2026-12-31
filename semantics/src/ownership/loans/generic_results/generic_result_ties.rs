use std::rc::Rc;

use super::loan_carriers::LoanCarriers;
use super::variable_ties::VariableTies;
use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::loans::BorrowHoldingTypes;
use crate::ownership::result_ties::ResultTies;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub struct GenericResultTies<'p> {
    shown: Rc<ResultTies<'p>>,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> GenericResultTies<'p> {
    pub fn beside(shown: Rc<ResultTies<'p>>) -> Self {
        let borrow_holding = BorrowHoldingTypes::new(shown.program());
        Self {
            shown,
            borrow_holding,
        }
    }

    fn through_variables(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        let result = callee.ty.function_result()?;
        if !LoanCarriers::include(result) {
            return None;
        }
        let declared = self.shown.declared_type(callee)?;
        let instantiations = &self.shown.program().ownership.single_instantiations;
        let declared = instantiations.instantiated(declared);
        if instantiations.leave_undecided(&declared) {
            return None;
        }
        VariableTies::of(&self.borrow_holding, &declared, &callee.ty)
    }
}

impl CallTies for GenericResultTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        let shown = self.shown.of(call)?;
        Some(match self.through_variables(call.callee) {
            Some(through_variables) => shown | through_variables,
            None => shown,
        })
    }

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        self.shown.leave_out(callee, position)
    }

    fn references_declared(&self, callee: &TypedExpr, position: usize) -> usize {
        self.shown.references_declared(callee, position)
    }

    fn lends_a_written_mut_at_the_call(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.shown).lends_a_written_mut_at_the_call(callee, position)
    }

    fn emitted_order(&self, call: PassedCall<'_>) -> Vec<usize> {
        self.shown.emitted_order(call)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.shown.kept_by_the_result_of(callee)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::GenericResultTies;
    use crate::ownership::OwnershipChecker;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::result_ties::ResultTies;
    use crate::types::{InstantiationReport, PassedCall};

    struct GivenBack;

    impl GivenBack {
        fn keeps_the_loans_of(value: &str) -> bool {
            let mut source = LambdaSource::new(&format!(
                "(defn same (a) a)
                 (defn main ()
                   (println (same 1))
                   (local n 1)
                   (local s (str \"a\"))
                   (local kept (same {value}))
                   (println 1))"
            ));
            OwnershipChecker::waived(source.program_mut(), &InstantiationReport::default());
            let ties = GenericResultTies::beside(Rc::new(ResultTies::new(source.program())));
            let call = PassedCall::of(source.bound("kept")).expect("the value is a call");
            ties.through_variables(call.callee).is_some()
        }
    }

    #[test]
    fn a_result_with_a_closure_keeps_its_loans() {
        for value in [
            "(fn () n)",
            "(some (fn () n))",
            "(vec (fn () n))",
            "(pair (fn () n) 1)",
            "(pair (fn () n) (fn () n))",
            "(pair (fn () n) (str \"b\"))",
        ] {
            assert!(GivenBack::keeps_the_loans_of(value), "{value}");
        }
    }

    #[test]
    fn a_result_without_a_closure_keeps_no_loan() {
        for value in ["(as-str s)", "(some (as-str s))"] {
            assert!(!GivenBack::keeps_the_loans_of(value), "{value}");
        }
    }
}
