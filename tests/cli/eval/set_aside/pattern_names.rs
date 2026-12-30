use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const SHAPES: &str = "(export color)\n(defenum color red blue)\n";
const MAKER: &str = "(use shapes color)\n(export make)\n(defn make () color/blue)\n";
const FAILED_USE: &str = "(use shapse color)";
const MADE: &str = "(use shapse color)\n(use maker make)";
const BARE_CASES: &str = "(defn k (c)\n  (match c (red \"red\") (blue \"blue\")))";
const LIST_CASE: &str = "(defn k (c)\n  (match c ((red n) n)))";
const UNRELATED: &str = "(defn g (x)\n  (* x 2))\n";

struct PatternName {
    evaluation: Evaluation,
}

impl PatternName {
    fn beside(name: &str, failing: &str, matching: &str) -> Self {
        let module = format!("{failing}\n{matching}\n{UNRELATED}");
        let evaluation = Evaluation::of(name, &module)
            .with_file("shapes.knv", SHAPES)
            .with_file("maker.knv", MAKER);
        Self { evaluation }
    }

    fn assert_reaches(&self, call: &str) {
        assert_eq!(self.evaluation.transcript(call), self.evaluation.check());
    }

    fn assert_reaches_beside(&self, call: &str) {
        let refusal = self.evaluation.transcript(call);
        assert!(refusal.contains("error[L0204]"), "{refusal}");
        assert!(refusal.contains("error[L0401]"), "{refusal}");
        assert!(!refusal.contains("set aside"), "{refusal}");
    }

    fn assert_prints(&self, call: &str, value: &str) {
        let outcome = self.evaluation.outcome(call);
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), value);
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
        assert!(!notes.contains("L0803"), "{notes}");
    }
}

#[test]
fn eval_reports_a_failed_enum_whose_case_a_bare_pattern_names() {
    let failing = "(defenum shade red blue 3)";
    PatternName::beside("eval_failed_case", failing, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_notes_a_failed_enum_once_beside_a_match_on_its_cases() {
    let failing = "(defenum shade red blue 3)";
    let pattern = PatternName::beside("eval_failed_case_beside", failing, BARE_CASES);
    assert_snapshot!(pattern.evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_an_enum_without_a_name_whose_case_a_bare_pattern_names() {
    let failing = "(defenum 3 red blue)";
    PatternName::beside("eval_nameless_case", failing, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_an_enum_without_a_name_whose_case_heads_a_list_pattern() {
    let failing = "(defenum () (red int) () 4)";
    PatternName::beside("eval_nameless_list", failing, LIST_CASE).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_a_failed_call_of_a_macro_that_writes_a_case() {
    let failing = "(use code fail)\n(use prelude/macros defmacro)\n(defmacro cases (first more ...)\n  (fail \"no\" first \"help\"))\n(cases red blue)";
    PatternName::beside("eval_macro_case", failing, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_a_call_of_a_failed_macro_that_writes_a_case() {
    let failing = "(defmacro cases)\n(cases red blue)";
    PatternName::beside("eval_failed_macro_case", failing, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_a_failed_use_whose_case_a_bare_pattern_of_an_open_type_names() {
    PatternName::beside("eval_open_case", FAILED_USE, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_a_failed_use_whose_case_a_bare_pattern_of_an_enum_names() {
    let matching = "(defn k ()\n  (match (make) (red 1) (blue 2)))";
    PatternName::beside("eval_enum_case", MADE, matching).assert_reaches("(k)");
}

#[test]
fn eval_notes_a_failed_use_once_beside_a_match_on_its_cases() {
    let matching = "(defn k ()\n  (match (make) (red 1) (blue 2)))";
    let pattern = PatternName::beside("eval_enum_case_beside", MADE, matching);
    assert_snapshot!(pattern.evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_failed_use_that_a_form_reaches_through_a_match() {
    let matching = "(defn h ()\n  (match (make) (red 1) (blue 2)))\n(defn k ()\n  (+ (h) 1))";
    PatternName::beside("eval_case_through", MADE, matching).assert_reaches("(k)");
}

#[test]
fn eval_reports_a_failed_use_whose_case_another_enum_of_the_module_has() {
    let matching = "(defenum shade red green)\n(defn k ()\n  (match (make) (red 1) (blue 2)))";
    PatternName::beside("eval_shared_case", MADE, matching).assert_reaches("(k)");
}

#[test]
fn eval_reports_a_failed_use_whose_case_an_evaluated_pattern_names() {
    let matched = "(match (make) (red 1) (blue 2))";
    PatternName::beside("eval_evaluated_case", MADE, "").assert_reaches(matched);
}

#[test]
fn eval_reports_a_failed_use_whose_case_an_evaluated_pattern_mistypes() {
    let matched = "(match (make) (red 1) (blue \"two\"))";
    let pattern = PatternName::beside("eval_mistyped_case", MADE, "");
    assert_snapshot!(pattern.evaluation.transcript(matched));
}

#[test]
fn eval_notes_a_failed_use_beside_a_type_error_inside_an_evaluated_match() {
    let matched = "(match (some 3) ((some n) (+ n \"one\")) (none 0))";
    let pattern = PatternName::beside("eval_error_inside_match", FAILED_USE, "");
    assert_snapshot!(pattern.evaluation.transcript(matched));
}

#[test]
fn eval_notes_a_failed_use_beside_a_type_error_before_an_evaluated_match() {
    let matched = "(do (+ 1 \"one\") (match (some 3) ((some n) n) (none 0)))";
    let pattern = PatternName::beside("eval_error_before_match", FAILED_USE, "");
    assert_snapshot!(pattern.evaluation.transcript(matched));
}

#[test]
fn eval_reports_a_failed_use_whose_case_a_mistyped_pattern_may_hold() {
    let matched = "(match 3 ((some red) red))";
    PatternName::beside("eval_mistyped_pattern", FAILED_USE, "").assert_reaches_beside(matched);
}

#[test]
fn eval_notes_a_failed_use_beside_a_call_of_a_match_with_too_many_arguments() {
    let matched = "(g (match 3 (red 1)) 4)";
    let pattern = PatternName::beside("eval_match_in_a_bad_call", FAILED_USE, "");
    assert_snapshot!(pattern.evaluation.transcript(matched));
}

#[test]
fn eval_notes_a_failed_use_beside_a_match_whose_arms_differ_in_type() {
    let matched = "(match 3 (4 1) (5 \"two\") (red 3))";
    let pattern = PatternName::beside("eval_arms_that_differ", FAILED_USE, "");
    assert_snapshot!(pattern.evaluation.transcript(matched));
}

#[test]
fn eval_reports_the_evaluated_forms_own_type_error_beside_a_failed_use() {
    let pattern = PatternName::beside("eval_own_type_error", FAILED_USE, "");
    assert_snapshot!(pattern.evaluation.transcript("(+ (g 1) \"one\")"));
}

#[test]
fn eval_reports_a_failed_use_whose_case_heads_a_list_pattern() {
    PatternName::beside("eval_list_case", FAILED_USE, LIST_CASE).assert_reaches("(k 4)");
}

#[test]
fn eval_notes_a_failed_use_and_a_list_pattern_of_its_case() {
    let pattern = PatternName::beside("eval_list_case_beside", FAILED_USE, LIST_CASE);
    assert_snapshot!(pattern.evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_failed_use_whose_qualified_case_a_pattern_names() {
    let matching = "(defn k ()\n  (match (make) (color/red 1) (color/blue 2)))";
    PatternName::beside("eval_qualified_case", MADE, matching).assert_reaches("(k)");
}

#[test]
fn eval_runs_a_match_that_binds_a_number_beside_a_failed_use() {
    let matching = "(defn k (o)\n  (match o ((some n) (+ n 1)) (none 0)))";
    PatternName::beside("eval_binder", FAILED_USE, matching).assert_prints("(k (some 1))", "2\n");
}

#[test]
fn eval_runs_an_evaluated_match_that_binds_a_number_beside_a_failed_use() {
    let matched = "(match (some 3) ((some n) n) (none 0))";
    PatternName::beside("eval_evaluated_binder", FAILED_USE, "").assert_prints(matched, "3\n");
}

#[test]
fn eval_runs_a_match_that_binds_the_name_of_a_failed_function() {
    let failing = "(defn n (x)\n  (+ x \"one\"))";
    let matching = "(defn k (o)\n  (match o ((some n) (+ n 1)) (none 0)))";
    PatternName::beside("eval_binder_of_function", failing, matching)
        .assert_prints("(k (some 1))", "2\n");
}

#[test]
fn eval_reports_a_call_of_a_missing_macro_that_writes_a_case() {
    PatternName::beside("eval_missing_macro_case", "(mine red blue)", BARE_CASES)
        .assert_reaches("(k 4)");
}

#[test]
fn eval_reports_a_call_whose_expansion_defines_nothing_that_writes_a_case() {
    let failing = "(use prelude/macros defmacro template)\n(defmacro cases (first more ...)\n  (template (\"text\" (unquote first))))\n(cases red blue)";
    PatternName::beside("eval_undefining_case", failing, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_a_call_of_a_macro_whose_body_defines_an_enum_that_writes_a_case() {
    let failing = "(use prelude/macros defmacro)\n(defmacro cases (first more ...)\n  (\"text\" (defenum (unquote first))))\n(cases red blue)";
    PatternName::beside("eval_body_enum_case", failing, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_a_kernel_enum_without_a_name_whose_case_a_bare_pattern_names() {
    let failing = "(use kernel enum)\n(enum 3 red blue)";
    PatternName::beside("eval_kernel_case", failing, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_an_enum_that_repeats_the_case_a_bare_pattern_names() {
    let failing = "(defenum shade red red blue)";
    PatternName::beside("eval_repeated_case", failing, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_runs_a_match_that_binds_an_enum_to_a_name_of_no_case_beside_a_failed_use() {
    let matching = "(defenum shade dark light)\n(defn k ()\n  (match shade/dark (other 7)))";
    PatternName::beside("eval_bound_enum", FAILED_USE, matching).assert_prints("(k)", "7\n");
}
