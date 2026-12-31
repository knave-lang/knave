use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const BARE_CASES: &str = "(defn k (c)\n  (match c (red \"red\") (blue \"blue\")))";
const LIST_CASE: &str = "(defn k (c)\n  (match c ((red n) n)))";
const UNRELATED: &str = "(defn g (x)\n  (* x 2))\n";

struct PatternName {
    evaluation: Evaluation,
}

impl PatternName {
    fn beside(name: &str, failing: &str, matching: &str) -> Self {
        let module = format!("{failing}\n{matching}\n{UNRELATED}");
        Self {
            evaluation: Evaluation::of(name, &module),
        }
    }

    fn assert_reaches(&self, call: &str) {
        assert_eq!(self.evaluation.transcript(call), self.evaluation.check());
    }

    fn assert_prints(&self, call: &str, value: &str) {
        let outcome = self.evaluation.outcome(call);
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), value);
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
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
fn eval_runs_a_match_that_binds_the_name_of_a_failed_function() {
    let failing = "(defn n (x)\n  (+ x \"one\"))";
    let matching = "(defn k (o)\n  (match o ((some n) (+ n 1)) (none 0)))";
    PatternName::beside("eval_binder_of_function", failing, matching)
        .assert_prints("(k (some 1))", "2\n");
}

#[test]
fn eval_reports_an_enum_that_repeats_the_case_a_bare_pattern_names() {
    let failing = "(defenum shade red red blue)";
    PatternName::beside("eval_repeated_case", failing, BARE_CASES).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_a_failed_enum_whose_case_heads_a_list_pattern() {
    let failing = "(defenum shade (red int) () 4)";
    PatternName::beside("eval_failed_list_case", failing, LIST_CASE).assert_reaches("(k 4)");
}

#[test]
fn eval_reports_a_failed_kernel_enum_whose_case_a_bare_pattern_names() {
    let failing = "(use kernel enum)\n(enum shade red blue 3)";
    let pattern = PatternName::beside("eval_kernel_case", failing, BARE_CASES);
    pattern.assert_reaches("(k 4)");
    pattern.assert_prints("(g 1)", "2\n");
}

#[test]
fn a_qualified_pattern_reaches_a_failed_enum_that_writes_its_case() {
    let matching = "(defn k (c)\n  (match c (color/red 1) (_ 2)))";
    PatternName::beside(
        "eval_qualified_case",
        "(defenum shade red blue 3)",
        matching,
    )
    .assert_reaches("(k 1)");
}

#[test]
fn a_qualified_pattern_reaches_a_failed_kernel_enum_that_writes_its_case() {
    let failing = "(use kernel enum)\n(enum shade red blue 3)";
    let matching = "(defn k (c)\n  (match c (color/red 1) (_ 2)))";
    PatternName::beside("eval_kernel_qualified_case", failing, matching).assert_reaches("(k 1)");
}

#[test]
fn a_match_that_binds_the_last_part_of_the_name_of_a_failed_trait_runs() {
    let matching = "(defn k (c)\n  (match c (red 1)))";
    PatternName::beside("eval_trait_part", "(deftrait shade/red 3)", matching)
        .assert_prints("(k 4)", "1\n");
}
