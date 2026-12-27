use super::argument_changes::ArgumentChanges;
use super::changed_arguments::ChangedArguments;
use super::changing_call::ChangingCall;
use super::effect_search::EffectSearch;
use super::effects::Effects;
use super::owner_reads::OwnerReads;
use crate::types::copy::CopyRules;
use crate::types::passing::PassedCall;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedProgram};

#[derive(Clone, Copy)]
pub struct ArgumentOrder<'p> {
    program: &'p TypedProgram,
}

impl<'p> ArgumentOrder<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn changing_call<'e>(
        &self,
        call: PassedCall<'e>,
        template: Option<&str>,
    ) -> Option<ChangingCall<'e>> {
        let changes = ChangedArguments::new(&self.program.ownership.parameter_modes);
        ChangingCall::of(call, template, changes)
    }

    pub fn changes_made_by(&self, arguments: &[TypedArgument]) -> ArgumentChanges {
        ArgumentChanges::new(
            (arguments.iter())
                .map(|read| self.effects_of(read))
                .collect(),
        )
    }

    pub fn can_be_kept_by_each(&self, possible: &[Option<ChangingCall>]) -> bool {
        (possible.windows(2)).all(|pair| Self::order_of(&pair[0]) == Self::order_of(&pair[1]))
            && (possible.iter().flatten()).all(|call| self.can_be_kept(call))
    }

    fn order_of(call: &Option<ChangingCall>) -> Option<(usize, Option<usize>)> {
        let call = call.as_ref()?;
        let assigned = call.assigned_value().map(|(position, _)| position);
        Some((call.last_read(), assigned))
    }

    fn can_be_kept(&self, call: &ChangingCall) -> bool {
        !self.ties_a_closure(call) || self.owner_reads(call).is_some()
    }

    pub fn owner_reads_beside_a_tied_closure<'e>(
        &self,
        call: &ChangingCall<'e>,
    ) -> Option<Vec<(usize, &'e TypedExpr)>> {
        (self.ties_a_closure(call))
            .then(|| self.owner_reads(call))
            .flatten()
    }

    fn owner_reads<'e>(&self, call: &ChangingCall<'e>) -> Option<Vec<(usize, &'e TypedExpr)>> {
        let read_first = call.read_first().into_iter();
        let effects: Vec<Effects> = read_first
            .map(|(_, argument)| self.effects_of(argument))
            .collect();
        let copy = CopyRules::new(&self.program.declarations, &self.program.generics);
        OwnerReads::new(call, copy).unchanged_by(&effects)
    }

    fn ties_a_closure(&self, call: &ChangingCall) -> bool {
        let read_first = call.read_first();
        (read_first.iter().enumerate())
            .filter(|(_, (_, argument))| EffectSearch::is_function(&argument.value))
            .any(|(order, (_, closure))| self.is_tied(call, closure, &read_first[order + 1..]))
    }

    fn is_tied(
        &self,
        call: &ChangingCall,
        closure: &TypedArgument,
        later: &[(usize, &TypedArgument)],
    ) -> bool {
        let effects = self.effects_of(closure);
        let is_written_here = matches!(closure.value.kind, TypedExprKind::Fn(_));
        (later.iter()).any(|(_, later)| {
            let later = self.effects_of(later);
            let share_a_change = if is_written_here {
                effects.share_a_change_as_a_closure(&later)
            } else {
                effects.share_a_change(&later)
            };
            share_a_change || call.may_run_a_closure_early() && effects.show_an_order(&later)
        })
    }

    pub fn value_read_first<'e>(
        &self,
        call: &ChangingCall<'e>,
    ) -> Option<(usize, &'e TypedArgument)> {
        let assigned = call.assigned_value()?;
        (self.shows_its_place(assigned.1, call)).then_some(assigned)
    }

    fn shows_its_place(&self, value: &TypedArgument, call: &ChangingCall) -> bool {
        let effects = self.effects_of(value);
        (call.read_first().into_iter()).any(|(_, read)| effects.meet(&self.effects_of(read)))
    }

    fn effects_of(&self, argument: &TypedArgument) -> Effects {
        EffectSearch::new(self.program).through_argument(argument)
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentOrder;
    use crate::types::call_order::ChangingCall;
    use crate::types::{PassedCall, TypedProgramFixture};

    struct OwnerFixture;

    impl OwnerFixture {
        const DEFINITIONS: &'static str = "(defstruct cat :age int :items (vec int))\n(defstruct dog :age int :items (vec int))\n(def push-sum! (rust \"{0}.push({1}() + {2})\" (fn ((mut (vec int)) (fn-mut () int) int) unit)))\n(def store! (rust \"{0}[{1}] = {2}\" (fn ((mut (vec int)) int int) unit)))\n(defn main ()\n  (local c (->cat 1 (vec)))\n  (local d (->dog 1 (vec)))\n  (fill! c (fn () 1))\n  (fill! d (fn () 1)))\n";
        const CHANGING_CLOSURE: &'static str = "(fn () (set! n 2) n)";
        const PRINTING_CLOSURE: &'static str = "(fn () (println n) n)";

        fn judged<A>(change: &str, judge: impl Fn(&ArgumentOrder, &ChangingCall) -> A) -> A {
            let source = format!(
                "{}(defstruct holder :run (fn (int) int))\n(def named (rust \"i64::abs\" (fn (int) int)))\n(deftrait sized (size-of-it (fn ((ref self)) int)))\n(impl sized int (size-of-it (s) (println 1) 1))\n(type called (fn (holder) int))\n(defn called (h) ((:run h) 1))\n(type call-lent (fn ((ref holder)) int))\n(defn call-lent (h) ((:run h) 1))\n(type apply-to-one (fn ((fn (int) int)) int))\n(defn apply-to-one (g) (g 1))\n(def shown (rust \"{{{{ println!(\\\"{{{{}}}}\\\", {{0}}); {{0}} }}}}\" (fn (int) int)))\n(def checked (rust \"{{{{ if {{0}} > 5 {{{{ return }}}} {{0}} }}}}\" (fn (int) int)))\n(type keep (fn ((fn (int) int)) unit))\n(defn keep (g) (do))\n(defn say (m) (println m) m)\n(type raise! (fn ((mut int)) int))\n(defn raise! (m) (set! m 4) (deref m))\n(defn ignore (m) (do))\n(def largest (rust \"i64::MAX\" int))\n(defn same (m) m)\n(type three (fn ((ref (vec int))) int))\n(defn three (items) 3)\n(type descend (fn (int) int))\n(defn descend (m) (if (= m 0) 0 (descend m)))\n(defstruct guard :id int)\n(impl destructor guard (drop (g) (println (:id g))))\n(type guard-id (fn ((ref guard)) int))\n(defn guard-id (g) (:id g))\n(defn run (f) (f))\n(defn fill! (x given)\n  (local n 1)\n  (local m 1)\n  (local v (vec 1))\n  (local g (->guard 1))\n  (local held (->holder say))\n  (local changes-n (fn () (set! n 2) n))\n  (local reads-n (fn () n))\n  (local does-nothing (fn () (do)))\n  (local r {change})\n  r)",
                Self::DEFINITIONS
            );
            let fixture = TypedProgramFixture::new(&source);
            let program = fixture.program();
            let call = PassedCall::of(fixture.last_let_value("fill!")).expect("a call");
            let template = if change.starts_with("(store!") {
                "{0}[{1}] = {2}"
            } else {
                "{0}.push({1}() + {2})"
            };
            let order = ArgumentOrder::new(program);
            let changing = order.changing_call(call, Some(template)).expect("a change");
            judge(&order, &changing)
        }

        fn reads_beside(closure: &str, later: &str) -> Option<usize> {
            Self::judged(
                &format!("(push-sum! (:items x) {closure} {later})"),
                |order, call| {
                    order
                        .owner_reads_beside_a_tied_closure(call)
                        .map(|reads| reads.len())
                },
            )
        }
    }

    #[test]
    fn a_read_beside_a_closure_that_shares_a_change_runs_before_the_call() {
        let later = "(do (set! n 3) (:age x))";
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, later);
        assert_eq!(reads, Some(1));
    }

    #[test]
    fn a_field_that_one_argument_reads_twice_is_read_once() {
        let later = "(do (set! n 3) (+ (:age x) (:age x)))";
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, later);
        assert_eq!(reads, Some(1));
    }

    #[test]
    fn a_closure_that_shares_no_change_ties_nothing() {
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, "(:age x)");
        assert_eq!(reads, None);
    }

    #[test]
    fn a_closure_that_reads_a_copied_local_ties_nothing() {
        let reads = OwnerFixture::reads_beside("(fn () n)", "(do (set! n 3) (:age x))");
        assert_eq!(reads, None);
    }

    #[test]
    fn a_read_that_is_not_copied_stays_in_its_argument() {
        let later = "(do (set! n 3) (len (:items x)))";
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, later);
        assert_eq!(reads, None);
    }

    #[test]
    fn a_read_of_a_field_that_its_argument_changes_stays_there() {
        let later = "(do (set! n 3) (set! (:age x) 5) (:age x))";
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, later);
        assert_eq!(reads, None);
    }

    #[test]
    fn a_closure_that_prints_ties_a_later_argument_that_prints() {
        let reads = OwnerFixture::reads_beside(OwnerFixture::PRINTING_CLOSURE, "(say (:age x))");
        assert_eq!(reads, Some(1));
    }

    #[test]
    fn a_closure_that_prints_ties_no_argument_that_only_reads() {
        let reads = OwnerFixture::reads_beside(OwnerFixture::PRINTING_CLOSURE, "(:age x)");
        assert_eq!(reads, None);
    }

    #[test]
    fn a_closure_that_changes_what_a_later_argument_reads_ties_it() {
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, "(+ n (:age x))");
        assert_eq!(reads, Some(1));
    }

    #[test]
    fn a_tied_closure_beside_a_read_that_is_not_copied_cannot_keep_its_order() {
        let is_kept = |later: &str| {
            let change = format!(
                "(push-sum! (:items x) {} {later})",
                OwnerFixture::CHANGING_CLOSURE
            );
            OwnerFixture::judged(&change, |order, call| order.can_be_kept(call))
        };
        assert!(!is_kept("(+ n (len (:items x)))"));
        assert!(is_kept("(len (:items x))"));
    }

    #[test]
    fn a_stored_value_runs_first_only_when_the_program_can_show_it() {
        let runs_first = |index: &str, value: &str| {
            OwnerFixture::judged(
                &format!("(store! (:items x) {index} {value})"),
                |order, call| order.value_read_first(call).is_some(),
            )
        };
        assert!(runs_first("(:age x)", "(do (set! (:age x) 2) 5)"));
        assert!(runs_first("(do (set! n 2) (:age x))", "n"));
        assert!(runs_first("(say (:age x))", "(say 5)"));
        assert!(!runs_first("(:age x)", "(say 5)"));
        assert!(!runs_first("(say (:age x))", "n"));
        assert!(runs_first("(say (:age x))", "(size-of-it n)"));
        assert!(runs_first("(do (set! n 2) (:age x))", "(checked 5)"));
        assert!(runs_first("(say (:age x))", "(do (local h g) 5)"));
    }

    #[test]
    fn two_calls_of_one_function_that_changes_its_parameter_tie_nothing() {
        let reads = OwnerFixture::reads_beside("(fn () (raise! n))", "(raise! (:age x))");
        assert_eq!(reads, None);
    }

    #[test]
    fn a_named_closure_ties_what_it_captured() {
        assert_eq!(
            OwnerFixture::reads_beside("changes-n", "(+ n (:age x))"),
            Some(1)
        );
        let later = "(do (set! n 3) (:age x))";
        assert_eq!(OwnerFixture::reads_beside("reads-n", later), Some(1));
        assert_eq!(
            OwnerFixture::reads_beside("(fn () (reads-n))", later),
            Some(1)
        );
    }

    #[test]
    fn a_closure_that_lends_a_local_is_tied_to_an_argument_that_changes_it() {
        let later = "(do (set! v (vec 2)) (:age x))";
        let reads = OwnerFixture::reads_beside("(fn () (three v))", later);
        assert_eq!(reads, Some(1));
    }

    #[test]
    fn a_change_inside_a_collection_update_ties_an_argument_that_reads_the_local() {
        let closure = "(fn () (do (assoc (vec 1) 0 (do (set! n 2) n)) 1))";
        let reads = OwnerFixture::reads_beside(closure, "(if (= n 1) (:age x) 2)");
        assert_eq!(reads, Some(1));
    }

    #[test]
    fn a_function_that_the_caller_gives_may_print() {
        let reads = OwnerFixture::reads_beside("(fn () (given))", "(say (:age x))");
        assert_eq!(reads, Some(1));
    }

    #[test]
    fn a_closure_whose_calls_show_nothing_ties_no_argument_that_prints() {
        let calls = [
            "(run (fn () m))",
            "(do (ignore m) 1)",
            "(do (ignore m) (ignore m) 1)",
            "(same m)",
            "largest",
            "(guard-id g)",
            "(guard-id (ref g))",
            "(:id g)",
            "(do (does-nothing) 1)",
            "(do (keep (fn (t) t)) 1)",
            "(if (= m 1) 1 2)",
        ];
        for call in calls {
            let reads = OwnerFixture::reads_beside(&format!("(fn () {call})"), "(say (:age x))");
            assert_eq!(reads, None, "{call}");
        }
    }

    #[test]
    fn a_closure_that_may_show_its_place_ties_an_argument_that_prints() {
        let shown = [
            "(+ m 1)",
            "(len v)",
            "(deref (at v 0))",
            "(do (push! v 1) 1)",
            "(do (assoc v 0 9) 1)",
            "(if (= v v) 1 2)",
            "(size-of-it m)",
            "(named m)",
            "(descend m)",
            "(loop (i m) (if (= i 1) (recur i) i))",
            "(do (->guard 1) 1)",
            "(:id (->guard 1))",
            "(do (set! g (->guard 1)) 1)",
            "(guard-id (->guard 1))",
            "(guard-id (ref (->guard 1)))",
            "((rust \"{{ println!(\\\"{{}}\\\", {0}); {0} }}\" (fn (int) int)) m)",
            "(do (set! m (+ m 1)) 1)",
            "((:run (->holder say)) 1)",
            "(called (->holder say))",
            "(call-lent held)",
            "(do (set! (at v 0) 3) 1)",
            "(apply-to-one say)",
            "(apply-to-one shown)",
        ];
        for value in shown {
            let reads = OwnerFixture::reads_beside(&format!("(fn () {value})"), "(say (:age x))");
            assert_eq!(reads, Some(1), "{value}");
        }
    }

    #[test]
    fn an_argument_that_may_leave_the_function_is_tied_to_a_closure_that_changes_a_local() {
        let leaving = "(checked (:age x))";
        assert_eq!(
            OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, leaving),
            Some(1)
        );
        assert_eq!(OwnerFixture::reads_beside("(fn () m)", leaving), None);
    }

    #[test]
    fn a_closure_that_leaves_only_itself_is_not_tied_to_an_argument_that_changes_a_local() {
        let later = "(do (set! n 3) (:age x))";
        let reads = OwnerFixture::reads_beside("(fn () (checked m))", later);
        assert_eq!(reads, None);
    }

    #[test]
    fn a_stored_value_runs_first_when_it_and_the_index_may_both_stop_the_program() {
        let runs_first = |value: &str| {
            let change = format!("(store! (:items x) (+ m (:age x)) {value})");
            OwnerFixture::judged(&change, |order, call| {
                order.value_read_first(call).is_some()
            })
        };
        assert!(runs_first("(+ m 1)"));
        assert!(runs_first("(if true (+ m 1) 1)"));
        assert!(!runs_first("(if true m 1)"));
    }
}
