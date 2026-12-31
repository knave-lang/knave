use crate::ownership::regions::checked_program::CheckedProgram;
use crate::types::ParameterRole;

struct CallingFunction {
    checked: CheckedProgram,
}

impl CallingFunction {
    const REPLACING: &str = "
        (defstruct tag :label (ref str) :size int)
        (defn put! (place next) (set! place next))
        (defn label-in ((entry (ref tag))) (:label entry))
        (type label-beside (fn ((ref str) (ref tag)) (ref str)))
        (defn label-beside (label entry) (println (:size entry)) label)
        (defn lent-label! (entry next) (put! entry next) (label-in entry))
        (defn replaced! (entry next) (put! entry next) (println (:size entry)) entry)";
    const CALLS: &str = "
        (defn main ()
          (let (entry (->tag \"a\" 1)) (call! entry (->tag \"b\" 2)))
          (let (entry (->tag \"a\" 1)) (lent-label! entry (->tag \"b\" 2)))
          (let (entry (->tag \"a\" 1)) (replaced! entry (->tag \"b\" 2)))
          (let (size 1) (put! size 2) (prn size)))";

    fn of(body: &str) -> Self {
        let calling =
            format!("(defn call! (entry next) (put! entry next) (println (:size entry)) {body})");
        Self {
            checked: CheckedProgram::of(&format!("{}{calling}{}", Self::REPLACING, Self::CALLS)),
        }
    }

    fn lends_only_its_content(&self) -> bool {
        let lambda = self.checked.lambda("call!");
        let regions = &self.checked.program().ownership.regions;
        let lenders = regions.of(ParameterRole::LendsContentAlone, lambda);
        (self.checked.parameter_names(lambda, &lenders)).contains(&"entry")
    }
}

#[test]
fn a_returned_copy_lends_only_the_text_in_it() {
    assert!(CallingFunction::of("entry").lends_only_its_content());
}

#[test]
fn a_part_that_a_match_binds_lends_only_the_text_in_it() {
    let matching = CallingFunction::of("(match entry ((tag label _) label))");
    assert!(matching.lends_only_its_content());
}

#[test]
fn a_returned_borrow_of_a_part_lends_the_place() {
    assert!(!CallingFunction::of("(ref (:size entry))").lends_only_its_content());
}

#[test]
fn a_borrow_of_the_place_in_an_option_lends_the_place() {
    assert!(!CallingFunction::of("(some (ref entry))").lends_only_its_content());
}

#[test]
fn a_call_that_returns_a_borrow_of_the_place_lends_it() {
    assert!(!CallingFunction::of("(label-in entry)").lends_only_its_content());
}

#[test]
fn a_call_whose_result_is_not_returned_does_not_lend_the_place() {
    let printing = CallingFunction::of("(let (label (label-in entry)) (println label)) entry");
    assert!(printing.lends_only_its_content());
}

#[test]
fn a_call_that_returns_another_argument_does_not_lend_the_place() {
    let returning = CallingFunction::of("(label-beside (:label entry) entry)");
    assert!(returning.lends_only_its_content());
}

#[test]
fn a_lent_part_that_a_local_keeps_lends_the_place() {
    let keeping =
        CallingFunction::of("(let (labels (vec \"c\")) (push! labels (label-in entry)) labels)");
    assert!(!keeping.lends_only_its_content());
}

#[test]
fn a_lent_part_that_a_loop_passes_on_lends_the_place() {
    let looping = CallingFunction::of(
        "(loop (label \"c\" count 0) (if (> count 1) label (recur (label-in entry) (+ count 1))))",
    );
    assert!(!looping.lends_only_its_content());
}

#[test]
fn a_lent_part_that_a_loop_starts_with_lends_the_place() {
    let looping = CallingFunction::of(
        "(loop (label (label-in entry) count 0) (if (> count 1) label (recur label (+ count 1))))",
    );
    assert!(!looping.lends_only_its_content());
}

#[test]
fn a_lent_part_that_a_match_binds_lends_the_place() {
    let matching = CallingFunction::of(
        "(match (some (label-in entry)) ((some label) (let (kept label) kept)) (none \"c\"))",
    );
    assert!(!matching.lends_only_its_content());
}

#[test]
fn a_lent_part_that_a_closure_returns_lends_the_place() {
    let calling = CallingFunction::of("(let (label (fn () (label-in entry))) (label))");
    assert!(!calling.lends_only_its_content());
}

#[test]
fn a_function_that_lends_a_changed_place_lends_the_place_of_its_caller() {
    assert!(!CallingFunction::of("(lent-label! entry next)").lends_only_its_content());
}

#[test]
fn a_function_that_returns_a_changed_copy_keeps_the_place_free() {
    assert!(CallingFunction::of("(replaced! entry next)").lends_only_its_content());
}

#[test]
fn a_function_that_calls_itself_keeps_the_place_free() {
    let repeating = CallingFunction::of("(if (> 1 2) (call! entry next) entry)");
    assert!(repeating.lends_only_its_content());
}
