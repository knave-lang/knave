use std::cell::RefCell;

use rustc_hash::FxHashMap;

use super::borrow_flows::BorrowFlows;
use super::carried_locals::CarriedLocals;
use super::chosen_flow::ChosenFlow;
use super::closure_flows::ClosureFlows;
use super::function_flows::FunctionFlows;
use crate::emit::held_locals::HeldLocals;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::FunctionFlow;
use crate::types::TypedLambda;

pub struct ClosureSearch<'r, 'p> {
    rules: &'r OwnerRules<'p>,
    known: RefCell<FxHashMap<*const TypedLambda, Vec<(HeldLocals, ChosenFlow)>>>,
}

impl<'r, 'p> ClosureSearch<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self {
            rules,
            known: RefCell::default(),
        }
    }

    pub fn functions(&self) -> FunctionFlows<'_, 'p> {
        FunctionFlows::new(self.rules, self)
    }

    fn known_flow(&self, lambda: &TypedLambda, starts: &HeldLocals) -> Option<ChosenFlow> {
        let known = self.known.borrow();
        let flows = known.get(&std::ptr::from_ref(lambda))?;
        let same = flows.iter().find(|(held, _)| held == starts)?;
        Some(same.1.clone())
    }

    fn followed(&self, lambda: &TypedLambda, starts: HeldLocals) -> ChosenFlow {
        let flows = BorrowFlows::within_closure(lambda);
        let locals = CarriedLocals::from(self.functions(), &flows, starts);
        ChosenFlow {
            flow: FunctionFlow {
                result: locals.returned_by(lambda),
                parameters: locals.written_to(&lambda.params),
            },
            stores: locals.stores().clone(),
        }
    }
}

impl ClosureFlows for ClosureSearch<'_, '_> {
    fn flow_of(&self, lambda: &TypedLambda, starts: HeldLocals) -> ChosenFlow {
        let starts = starts.known_in(lambda);
        if let Some(known) = self.known_flow(lambda, &starts) {
            return known;
        }
        let flow = self.followed(lambda, starts.clone());
        let mut known = self.known.borrow_mut();
        let flows = known.entry(std::ptr::from_ref(lambda)).or_default();
        flows.push((starts, flow.clone()));
        flow
    }
}

#[cfg(test)]
mod tests {
    use super::ClosureSearch;
    use crate::emit::followed_borrows::FollowedCall;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::ownership::CarriedType;
    use crate::types::PassedCall;

    struct NestedFixture;

    impl NestedFixture {
        fn closures(depth: usize) -> String {
            (0..depth).rev().fold("\"s\"".to_string(), |body, level| {
                let inner = level + 1;
                format!("(apply-it f{level} (fn (f{inner}) (println (size f{inner})) {body}))")
            })
        }

        fn searched_closures(depth: usize) -> usize {
            let body = Self::closures(depth);
            let program = TestProgram::checked(
                format!(
                    "(deftype file (rust \"std::fs::File\"))
                     (type size (fn ((ref file)) int))
                     (defn size (f) 1)
                     (type apply-it (where (a b) (fn (a (fn (a) b)) b)))
                     (defn apply-it (v f) (f v))
                     (defn build ((f0 (ref file))) (local x {body}) (println x))
                     (defn main ())"
                )
                .leak(),
            );
            let plan = program.plan();
            let rules = OwnerRules::new(program.program(), &plan, program.definition("build"));
            let call = PassedCall::of(program.last_let_value("build")).expect("a call");
            let search = ClosureSearch::new(&rules);
            let result =
                FollowedCall::new(search.functions(), call).result_of(0, CarriedType::Whole);
            assert!(result.is_free());
            let known = search.known.borrow();
            known.values().map(Vec::len).sum()
        }
    }

    #[test]
    fn a_search_follows_each_nested_closure_a_fixed_number_of_times() {
        let shallow = NestedFixture::searched_closures(4);
        assert_eq!(NestedFixture::searched_closures(8), 2 * shallow);
    }
}
