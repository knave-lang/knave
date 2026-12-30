use crate::eval::set_aside::evaluation::Evaluation;

struct WrittenName;

impl WrittenName {
    fn assert_reaches(name: &str, failing: &str, evaluated: &str) {
        let evaluation = Evaluation::of(name, failing);
        let failure = evaluation.check();
        let refusal = evaluation.transcript(evaluated);
        let title = failure.lines().find(|line| line.starts_with("error"));
        assert!(
            refusal.contains(title.expect("the module does not check")),
            "{refusal}"
        );
        assert!(!refusal.contains("set aside"), "{refusal}");
    }
}

#[test]
fn eval_reports_a_malformed_use_that_writes_an_evaluated_name() {
    WrittenName::assert_reaches("eval_written_import", "(use shapes 3 area)\n", "(area 3)");
}

#[test]
fn eval_reports_a_malformed_use_that_writes_the_owner_of_an_evaluated_name() {
    WrittenName::assert_reaches("eval_written_owner", "(use shapes 3 color)\n", "color/red");
}

#[test]
fn eval_reports_a_malformed_definition_that_writes_an_evaluated_name() {
    WrittenName::assert_reaches("eval_written_definition", "(def f 1 2)\n", "f");
}

#[test]
fn eval_reports_a_failed_macro_call_that_writes_an_evaluated_name() {
    let failing = "(use code fail)\n(use prelude/macros defmacro)\n(defmacro make (name)\n  (fail \"no\" name \"help\"))\n(make f)\n";
    WrittenName::assert_reaches("eval_written_call", failing, "(f 1)");
}
