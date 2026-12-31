use crate::eval::set_aside::evaluation::Evaluation;

const UNWRITTEN: &str = "(defn g (x)\n  (* x 3))\n";
const HALF: &str = "(defn f (x)\n  (/ x 2))";
const ADDED: &str = "(defn f (x)\n  (+ x 100))";
const AREA_OF_A_POINT: &str = "(defstruct point :x int)\n(deftrait sized\n  (area (fn ((ref self)) int)))\n(defn j ()\n  (area (->point 4)))";
const TRAIT_WITH_A_DEFAULT: &str =
    "(export sized)\n(deftrait sized\n  (area (fn ((ref self)) int)\n    7))\n";

struct FailedCall {
    evaluation: Evaluation,
}

impl FailedCall {
    fn beside(sound: &str, name: &str, call: &str) -> Self {
        let module = format!("{sound}\n{call}\n{UNWRITTEN}");
        let evaluation = Evaluation::of(name, &module);
        Self {
            evaluation: evaluation.with_file("shapes.knv", TRAIT_WITH_A_DEFAULT),
        }
    }

    fn assert_stops_only(&self, user: &str) {
        self.assert_stops(user);
        self.assert_runs("(g 1)", "3\n");
    }

    fn assert_stops(&self, user: &str) {
        assert_eq!(self.evaluation.transcript(user), self.evaluation.check());
    }

    fn assert_runs(&self, forms: &str, printed: &str) {
        let outcome = self.evaluation.outcome(forms);
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), printed);
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
    }
}

#[test]
fn a_misspelled_type_stops_the_users_of_its_function() {
    FailedCall::beside(HALF, "eval_tpye", "(tpye f (fn (float) float))").assert_stops_only("(f 5)");
}

#[test]
fn a_misspelled_type_stops_a_call_that_its_signature_would_overflow() {
    FailedCall::beside(ADDED, "eval_tpye_small", "(tpye f (fn (u8) u8))")
        .assert_stops_only("(f 200)");
}

#[test]
fn a_misspelled_impl_stops_the_users_of_its_trait() {
    let call = "(imp sized point\n  (area (self) (:x self)))";
    FailedCall::beside(AREA_OF_A_POINT, "eval_imp", call).assert_stops_only("(j)");
}

#[test]
fn a_misspelled_derive_stops_a_form_that_only_constructs_its_type() {
    let call = "(derrive point eq)";
    FailedCall::beside(AREA_OF_A_POINT, "eval_derrive", call)
        .assert_stops_only("(= (->point 1) (->point 1))");
}

#[test]
fn a_misspelled_impl_of_an_imported_trait_stops_the_users_of_its_methods() {
    FailedCall::beside("(use shapes sized)", "eval_imp_imported", "(imp sized int)")
        .assert_stops_only("(area 5)");
}

#[test]
fn a_failed_call_of_a_macro_of_the_module_stops_the_users_of_each_name_it_writes() {
    let sound = format!("{ADDED}\n(defrule sig ((n) (type n (fn (u8) u8))))");
    FailedCall::beside(&sound, "eval_sig_extra", "(sig f extra)").assert_stops_only("(f 200)");
}

#[test]
fn a_failed_call_stops_the_users_of_a_name_that_it_writes_inside_a_list() {
    let sound = format!("{HALF}\n(defrule sigs ((3) 4))");
    FailedCall::beside(&sound, "eval_sigs", "(sigs ((u8 f)))").assert_stops_only("(f 5)");
}

#[test]
fn a_misspelled_type_in_a_do_stops_the_users_of_its_function() {
    let call = "(do\n  (tpye f (fn (float) float))\n  (defn h (x) x))";
    FailedCall::beside(HALF, "eval_tpye_in_do", call).assert_stops_only("(f 5)");
}

#[test]
fn each_failed_call_in_a_do_stops_the_users_of_its_own_names() {
    let sound = format!("{HALF}\n(defn k (x)\n  (/ x 2))");
    let call = "(do\n  (tpye f (fn (float) float))\n  (tpye k (fn (float) float)))";
    let failed = FailedCall::beside(&sound, "eval_two_in_do", call);
    failed.assert_stops("(f 5)");
    failed.assert_stops("(k 5)");
}

#[test]
fn a_misspelled_definer_stops_the_users_of_a_kernel_form_that_it_could_replace() {
    FailedCall::beside(HALF, "eval_defnn_if", "(defnn if (x)\n  x)")
        .assert_stops_only("(if true 1 2)");
}

#[test]
fn a_misspelled_definer_stops_the_users_of_a_function_that_its_body_calls() {
    let failed = FailedCall::beside(HALF, "eval_defnn", "(defnn h (x)\n  (g x))");
    failed.assert_stops("(g 1)");
    failed.assert_runs("(f 4)", "2\n");
}

#[test]
fn a_malformed_defn_does_not_stop_the_users_of_a_function_that_its_body_calls() {
    let failed = FailedCall::beside(HALF, "eval_known_defn", "(defn h x\n  (g x))");
    failed.assert_runs("(g 1)", "3\n");
}

#[test]
fn a_malformed_kernel_form_does_not_stop_the_users_of_a_name_inside_its_types() {
    let call = "(trait h\n  (area (fn (g) g))\n  3)";
    let failed = FailedCall::beside("(use kernel trait)", "eval_known_trait", call);
    failed.assert_runs("(g 1)", "3\n");
}

#[test]
fn a_call_whose_macro_writes_a_malformed_definition_stops_no_other_name() {
    let sound = "(defrule make ((name used) (def name 1 (used 1))))";
    FailedCall::beside(sound, "eval_known_by_macro", "(make h g)").assert_runs("(g 1)", "3\n");
}

#[test]
fn a_call_whose_macro_writes_a_mistyped_definition_stops_no_other_name() {
    let sound = "(defrule make ((name used) (defn name () (+ 1 \"one\" (used 1)))))";
    FailedCall::beside(sound, "eval_mistyped_by_macro", "(make h g)").assert_runs("(g 1)", "3\n");
}

#[test]
fn a_failed_call_of_a_prelude_macro_that_defines_nothing_stops_no_name() {
    FailedCall::beside(HALF, "eval_failed_when", "(when g)").assert_runs("(g 1)", "3\n");
}

#[test]
fn a_call_of_a_function_at_the_top_level_does_not_stop_the_users_of_its_arguments() {
    FailedCall::beside(HALF, "eval_top_level_call", "(f (g 1))").assert_runs("(g 1)", "3\n");
}
