use super::chosen_flow::ChosenFlow;
use super::function_choices::KnownFunction;
use super::function_flows::{ArgumentFunctions, FunctionFlows};
use super::passed_borrow::PassedBorrow;
use crate::emit::changed_locals::ChangedLocals;
use crate::emit::store_target::StoreTarget;
use crate::emit::store_targets::StoreTargets;
use crate::ownership::{CalledSignature, CarriedIterators, CarriedType, FollowedArgument};
use crate::types::{PassedCall, TypedLambda};

#[derive(Clone, Copy)]
pub struct FollowedCall<'r, 'e, 'p> {
    flows: FunctionFlows<'r, 'p>,
    call: PassedCall<'e>,
}

impl<'r, 'e, 'p> FollowedCall<'r, 'e, 'p> {
    pub fn new(flows: FunctionFlows<'r, 'p>, call: PassedCall<'e>) -> Self {
        Self { flows, call }
    }

    pub fn result_of(self, position: usize, carried: CarriedType) -> CarriedType {
        let passed = self.passed(position, carried);
        (self.flows.choices(self.call.callee).iter())
            .map(|choice| match choice {
                KnownFunction::Signature(signature) => {
                    self.returned_by(signature, position, &passed)
                }
                KnownFunction::Closure(lambda) => {
                    self.through_closure(lambda, position, &passed).flow.result
                }
                KnownFunction::Unseen(_) => CarriedType::Whole,
            })
            .fold(CarriedType::Free, CarriedType::merged)
    }

    fn returned_by(
        self,
        signature: &CalledSignature<'p>,
        position: usize,
        passed: &CarriedType,
    ) -> CarriedType {
        let result = self.followed(signature, position, passed).result();
        if signature.shape().author.is_the_prelude() && self.drops_plainly(position, passed) {
            CarriedIterators::of(&result).with_a_plain_outermost()
        } else {
            result
        }
    }

    fn drops_plainly(self, position: usize, passed: &CarriedType) -> bool {
        let argument = &self.call.arguments[position];
        let held = self.flows.rules().held_borrows();
        matches!(passed, CarriedType::Reference(_))
            || !held.drop_may_read(&argument.value.ty, CarriedIterators::of(passed).drop())
    }

    pub fn result_of_callee(self) -> CarriedType {
        self.callee_flow()
            .map_or(CarriedType::Whole, |callee| callee.flow.result)
    }

    pub fn stores_of_callee(self) -> StoreTargets {
        let flow = self.callee_flow().map(|callee| callee.flow);
        let is_changed =
            |other: usize| (flow.as_ref()).is_none_or(|flow| !flow.parameters[other].is_free());
        let mut stores = StoreTargets::default();
        stores.extend(self.changed_by(is_changed));
        stores
    }

    fn callee_flow(self) -> Option<ChosenFlow> {
        let nothing = vec![CarriedType::Free; self.call.arguments.len()];
        self.flows.of(self.call.callee, &nothing)
    }

    pub fn stores_of(self, position: usize, carried: CarriedType) -> StoreTargets {
        let mut stores = StoreTargets::default();
        if TypedLambda::inlinable_literal(self.call.callee).is_some() {
            return stores;
        }
        let passed = self.passed(position, carried);
        for choice in self.flows.choices(self.call.callee) {
            match choice {
                KnownFunction::Signature(signature) => {
                    let followed = self.followed(&signature, position, &passed);
                    stores.extend(self.stored_by_signature(&followed, position).iter());
                }
                KnownFunction::Closure(lambda) => {
                    stores.extend(self.stored_by_closure(lambda, position, &passed).iter());
                }
                KnownFunction::Unseen(_) => {
                    stores.extend(self.stored_by_an_unseen_callee(|other| other != position));
                }
            }
        }
        stores
    }

    fn passed(self, position: usize, carried: CarriedType) -> CarriedType {
        PassedBorrow::of(self.flows.rules(), &self.call.arguments[position]).around(carried)
    }

    fn followed<'s>(
        self,
        signature: &'s CalledSignature<'p>,
        position: usize,
        passed: &CarriedType,
    ) -> FollowedArgument<'s, 'p> {
        let functions = ArgumentFunctions::new(self.flows, self.call.arguments);
        FollowedArgument::new(signature, (position, passed), &functions)
    }

    fn through_closure(
        self,
        lambda: &'e TypedLambda,
        position: usize,
        passed: &CarriedType,
    ) -> ChosenFlow {
        let mut inputs = vec![CarriedType::Free; self.call.arguments.len()];
        inputs[position] = passed.clone();
        self.flows.through_closure(lambda, &inputs)
    }

    fn stored_by_signature(
        self,
        followed: &FollowedArgument<'_, '_>,
        position: usize,
    ) -> StoreTargets {
        let mut stores = StoreTargets::default();
        for (other, argument) in self.call.arguments.iter().enumerate() {
            let inputs = followed.inputs_of(other);
            let known = inputs.and_then(|inputs| self.flows.of(&argument.value, &inputs));
            match known {
                Some(function) => stores.extend(function.stores.iter()),
                None if other != position && followed.may_be_stored_in(other) => {
                    stores.extend(ChangedLocals::new(self.flows.rules()).of_argument(argument));
                }
                None => {}
            }
        }
        stores
    }

    fn stored_by_closure(
        self,
        lambda: &'e TypedLambda,
        position: usize,
        passed: &CarriedType,
    ) -> StoreTargets {
        let ChosenFlow { flow, mut stores } = self.through_closure(lambda, position, passed);
        let is_changed = |other: usize| other != position && !flow.parameters[other].is_free();
        stores.extend(self.changed_by(is_changed));
        stores
    }

    fn stored_by_an_unseen_callee(
        self,
        is_changed: impl Fn(usize) -> bool,
    ) -> impl Iterator<Item = StoreTarget<'e>> {
        let callee = ChangedLocals::new(self.flows.rules()).of_callee(self.call.callee);
        callee.into_iter().chain(self.changed_by(is_changed))
    }

    fn changed_by(self, is_changed: impl Fn(usize) -> bool) -> Vec<StoreTarget<'e>> {
        let changed = ChangedLocals::new(self.flows.rules());
        (self.call.arguments.iter().enumerate())
            .filter(|(other, _)| is_changed(*other))
            .flat_map(|(_, argument)| changed.of_argument(argument))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{FollowedCall, StoreTarget};
    use crate::emit::followed_borrows::ClosureSearch;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::ownership::CarriedType;
    use crate::types::PassedCall;

    struct StoreFixture;

    impl StoreFixture {
        fn targets(call: &str) -> Vec<String> {
            let program = TestProgram::checked(
                format!(
                    "(deftype file (rust \"std::fs::File\"))
                     (deftype (cell item) (rust \"std::cell::RefCell<{{0}}>\"))
                     (def fill (rust \"{{0}}.replace({{1}})\"
                       (where ('a) (fn ((ref (cell (ref 'a file))) (ref 'a file)) (ref 'a file)))))
                     (def count-with! (rust \"count({{0}}, {{1}})\"
                       (where ('a 'b) (fn ((mut (vec (ref 'a file))) (ref 'b file)) int))))
                     (def move-all! (rust \"{{0}}.append({{1}})\"
                       (where ('a) (fn ((mut (vec (ref 'a file))) (mut (vec (ref 'a file)))) unit))))
                     (def new-cell (rust \"std::cell::RefCell::new({{0}})\"
                       (where (a) (fn (a) (cell a)))))
                     (def count-up! (rust \"count({{0}}, {{1}})\"
                       (where ('a) (fn ((mut int) (ref 'a file)) (ref 'a file)))))
                     (type pass-on (where ('a) (fn ((fn-mut ((ref 'a file)) unit) (ref 'a file)) unit)))
                     (defn pass-on (g h) (g h))
                     (defn put! (kept item) (push! kept item) item)
                     (defn compare (kept item) (println (len kept)) item)
                     (type build (fn ((ref file) (ref (cell (ref file)))) int))
                     (defn build (f kept-cell)
                       (local v (vec f))
                       (local w (vec f))
                       (local n 1)
                       (local own-cell (new-cell f))
                       (local plain (fn ((h (ref file))) h))
                       (local storing (fn ((h (ref file))) (push! v h) h))
                       (local counting (fn ((count (mut int)) (h (ref file))) h))
                       (local x {call})
                       (println (len v) n)
                       1)
                     (defn main ())"
                )
                .leak(),
            );
            let plan = program.plan();
            let definition = program.definition("build");
            let rules = OwnerRules::new(program.program(), &plan, definition);
            let value = program.last_let_value("build");
            let call = PassedCall::of(value).expect("the last local's value is a call");
            let closures = ClosureSearch::new(&rules);
            let known = closures.functions();
            let position = call.arguments.len() - 1;
            (FollowedCall::new(known, call).stores_of(position, CarriedType::Whole))
                .iter()
                .map(|target| match target {
                    StoreTarget::Local(local, _) => {
                        program.program().bindings.get(local).name().to_string()
                    }
                    StoreTarget::Through(_) | StoreTarget::Elsewhere => "elsewhere".to_string(),
                })
                .collect()
        }
    }

    #[test]
    fn a_call_stores_an_argument_in_the_local_that_it_changes() {
        assert_eq!(StoreFixture::targets("(put! v f)"), ["v"]);
    }

    #[test]
    fn a_call_stores_an_argument_in_a_local_that_changes_inside() {
        assert_eq!(StoreFixture::targets("(fill own-cell f)"), ["own-cell"]);
    }

    #[test]
    fn a_call_stores_nothing_in_a_local_that_holds_no_borrow() {
        assert!(StoreFixture::targets("(count-up! n f)").is_empty());
        assert!(StoreFixture::targets("(counting n f)").is_empty());
    }

    #[test]
    fn a_call_stores_no_argument_in_itself() {
        assert_eq!(StoreFixture::targets("(move-all! v w)"), ["v"]);
    }

    #[test]
    fn a_call_whose_signature_keeps_an_argument_apart_stores_nothing() {
        assert!(StoreFixture::targets("(count-with! v f)").is_empty());
    }

    #[test]
    fn a_call_stores_an_argument_elsewhere_through_a_borrow_that_changes_inside() {
        assert_eq!(StoreFixture::targets("(fill kept-cell f)"), ["elsewhere"]);
    }

    #[test]
    fn a_call_that_only_reads_its_other_arguments_stores_nothing() {
        assert!(StoreFixture::targets("(compare v f)").is_empty());
        assert!(StoreFixture::targets("(plain f)").is_empty());
    }

    #[test]
    fn a_closure_that_changes_a_captured_value_stores_its_argument_elsewhere() {
        assert_eq!(StoreFixture::targets("(storing f)"), ["elsewhere"]);
        assert_eq!(
            StoreFixture::targets("((if (> n 0) storing plain) f)"),
            ["elsewhere"]
        );
    }

    #[test]
    fn a_chosen_closure_stores_its_argument_in_the_local_that_it_changes() {
        let call = "((if (> n 0) (fn ((h (ref file))) (push! v h) 1) (fn ((h (ref file))) 2)) f)";
        assert_eq!(StoreFixture::targets(call), ["v"]);
    }

    #[test]
    fn a_chosen_closure_stores_its_argument_through_another() {
        let writes = "(fn ((kept (mut (vec (ref file)))) (h (ref file))) (push! kept h) 1)";
        let call = format!("((if (> n 0) {writes} {writes}) (mut v) f)");
        assert_eq!(StoreFixture::targets(&call), ["v"]);
        let reads = "(fn ((kept (mut (vec (ref file)))) (h (ref file))) (len kept))";
        let call = format!("((if (> n 0) {reads} {reads}) (mut v) f)");
        assert!(StoreFixture::targets(&call).is_empty());
    }

    #[test]
    fn a_chosen_closure_stores_its_argument_through_a_captured_reference() {
        let writes = "(fn ((h (ref file))) (fill kept-cell h) 1)";
        let call = format!("((if (> n 0) {writes} {writes}) f)");
        assert_eq!(StoreFixture::targets(&call), ["elsewhere"]);
    }

    #[test]
    fn a_chosen_closure_stores_its_argument_through_a_function_that_it_takes() {
        let writes = "(fn ((g (fn-mut ((ref file)) unit)) (h (ref file))) (pass-on g h) 1)";
        let call = format!("((if (> n 0) {writes} {writes}) (fn (h) (push! v h)) f)");
        assert!(StoreFixture::targets(&call).contains(&"v".to_string()));
    }

    #[test]
    fn a_closure_called_in_place_stores_nothing() {
        assert!(StoreFixture::targets("((fn (kept h) (println (len kept)) h) v f)").is_empty());
    }
}
