use crate::eval::evaluation::Evaluation;
use crate::support::outcome::Outcome;

const SHAPES: &str = "(export area)\n(defn area (n) (* n 3))\n";
const UNRELATED: &str = "(defn g (x)\n  (* x 2))\n";
const TAKES_AN_OPTION: &str = "(type k (fn ((option int)) int))\n(defn k (x) 1)";

struct OutsideName {
    evaluation: Evaluation,
}

impl OutsideName {
    fn also_in(name: &str, module: &str) -> Self {
        let module = format!("{module}\n{UNRELATED}");
        let evaluation = Evaluation::of(name, &module).with_file("shapes.knv", SHAPES);
        Self { evaluation }
    }

    fn assert_stops_only(&self, user: &str) {
        self.assert_stops(user);
        self.assert_runs_a_form_that_does_not_use_it();
    }

    fn assert_stops(&self, user: &str) {
        let refused = self.evaluation.outcome(user);
        let errors = self.evaluation.check();
        let title = errors.lines().find(|line| line.starts_with("error"));
        assert_eq!(refused.stdout(), "");
        let refusal = refused.assert_exit_code(1).stderr();
        assert!(
            refusal.contains(title.expect("the module fails")),
            "{refusal}"
        );
    }

    fn assert_runs_a_form_that_does_not_use_it(&self) {
        let outcome = self.evaluation.outcome("(g 1)");
        assert_eq!(outcome.stdout(), "2\n");
        let notes = Outcome::stderr(&outcome.assert_exit_code(0));
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
    }
}

#[test]
fn a_malformed_defn_of_a_prelude_name_stops_only_its_users() {
    OutsideName::also_in("eval_prelude_defn", "(defn inc)").assert_stops_only("(inc 1)");
}

#[test]
fn a_malformed_defn_of_a_prelude_name_stops_a_form_that_reaches_a_user() {
    let module = "(defn max)\n(defn k () (max 3 4))";
    OutsideName::also_in("eval_prelude_through", module).assert_stops_only("(k)");
}

#[test]
fn a_malformed_def_of_a_prelude_name_stops_only_its_users() {
    OutsideName::also_in("eval_prelude_def", "(def inc 1 2)").assert_stops_only("(inc 1)");
}

#[test]
fn a_malformed_use_that_writes_a_prelude_name_stops_only_its_users() {
    OutsideName::also_in("eval_prelude_use", "(use shapes 3 inc)").assert_stops_only("(inc 1)");
}

#[test]
fn a_malformed_use_that_lists_a_prelude_name_stops_only_its_users() {
    OutsideName::also_in("eval_prelude_list", "(use shapes (inc))").assert_stops_only("(inc 1)");
}

#[test]
fn a_malformed_defmacro_of_a_prelude_name_stops_only_its_users() {
    OutsideName::also_in("eval_prelude_defmacro", "(defmacro inc)").assert_stops_only("(inc 1)");
}

#[test]
fn a_malformed_deftype_that_writes_a_prelude_type_stops_only_its_users() {
    let module = format!("(deftype 3 option)\n{TAKES_AN_OPTION}");
    OutsideName::also_in("eval_prelude_deftype", &module).assert_stops_only("(k none)");
}

#[test]
fn a_macro_call_that_fails_on_a_prelude_name_stops_only_its_users() {
    let module = "(defrule make ((name) 3 4 (name)) 5)\n(make inc)";
    let evaluation = OutsideName::also_in("eval_prelude_failed_macro", module);
    evaluation.assert_stops("(inc 1)");
}

#[test]
fn a_macro_call_that_matches_no_rule_stops_only_the_users_of_a_prelude_name() {
    let module = "(defrule make ((name value more) (def name value)))\n(make inc 3)";
    OutsideName::also_in("eval_prelude_no_rule", module).assert_stops_only("(inc 1)");
}

#[test]
fn a_malformed_defn_of_a_prelude_case_stops_only_its_users() {
    OutsideName::also_in("eval_prelude_case", "(defn some)").assert_stops_only("(some 1)");
}

#[test]
fn a_malformed_defn_of_a_name_that_a_sound_use_brings_stops_only_its_users() {
    let module = "(use shapes area)\n(defn area)";
    OutsideName::also_in("eval_used_name", module).assert_stops_only("(area 1)");
}

struct UnreachedName;

impl UnreachedName {
    fn assert_runs(name: &str, module: &str) {
        let evaluation = Evaluation::of(name, &format!("{module}\n"));
        let outcome = evaluation.outcome("(g 1)");
        assert_eq!(outcome.stdout(), "2\n");
        outcome.assert_exit_code(0);
    }
}

#[test]
fn a_function_that_binds_the_name_of_a_malformed_defn_runs() {
    UnreachedName::assert_runs("eval_prelude_local", "(defn inc)\n(defn g (inc) (* inc 2))");
}

#[test]
fn a_defn_without_a_name_does_not_stop_the_users_of_a_function_that_its_body_calls() {
    let module = "(defn (x) (* x 1))\n(defn g (x) (* x 2))";
    UnreachedName::assert_runs("eval_nameless_body", module);
}

#[test]
fn a_def_without_a_name_does_not_stop_the_users_of_its_value() {
    UnreachedName::assert_runs("eval_nameless_def", "(def 3 inc)\n(defn g (x) (inc x))");
}

#[test]
fn a_malformed_defn_of_a_name_that_only_a_prelude_macro_writes_stops_no_form() {
    UnreachedName::assert_runs("eval_macro_name", "(defn +)\n(defn g (x) (inc x))");
}

#[test]
fn a_malformed_use_that_writes_a_name_of_the_module_does_not_stop_its_users() {
    UnreachedName::assert_runs("eval_own_name", "(use shapes 3 g)\n(defn g (x) (* x 2))");
}

#[test]
fn a_malformed_impl_does_not_stop_the_users_of_a_prelude_type_that_it_writes() {
    let module = "(impl 3 int)\n(type g (fn (int) int))\n(defn g (x) (* x 2))";
    UnreachedName::assert_runs("eval_impl_type", module);
}
