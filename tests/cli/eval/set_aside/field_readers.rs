use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const UNTYPED_FIELD: &str = "(defstruct point :x int :y)";
const REPEATED_FIELD: &str = "(defstruct point :x int :x int)";
const UNMARKED_FIELD: &str = "(defstruct point y int)";
const MISSING_FIELD: &str = "(defstruct point 3 int)";
const READER: &str = "(defn k (p)\n  (:x p))";
const SETTER: &str = "(defn k (p)\n  (assoc p :x 2))";
const UNRELATED: &str = "(defn g (x)\n  (* x 2))\n";

struct FieldReader {
    evaluation: Evaluation,
}

impl FieldReader {
    fn beside(name: &str, structure: &str, reader: &str) -> Self {
        let module = format!("{structure}\n{reader}\n{UNRELATED}");
        let shapes = "(export ->point)\n(defstruct point :x int)\n";
        Self {
            evaluation: Evaluation::of(name, &module).with_file("shapes.knv", shapes),
        }
    }

    fn assert_reaches_the_struct(&self) {
        assert_eq!(self.evaluation.transcript("(k 1)"), self.evaluation.check());
    }

    fn assert_leaves_notes(&self, count: usize) {
        let notes = self.evaluation.outcome("(k 1)").stderr();
        assert_eq!(notes.matches("`eval` set aside").count(), count, "{notes}");
    }

    fn assert_adds_no_note(&self) {
        let outcome = self.evaluation.outcome("(g 1)");
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), "2\n");
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
    }
}

#[test]
fn eval_reports_a_struct_that_does_not_expand_whose_field_a_form_reads() {
    FieldReader::beside("eval_untyped_read", UNTYPED_FIELD, READER).assert_reaches_the_struct();
}

#[test]
fn eval_notes_a_struct_that_does_not_expand_once_beside_a_reader_of_its_field() {
    let reader = FieldReader::beside("eval_untyped_beside", UNTYPED_FIELD, READER);
    assert_snapshot!(reader.evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_struct_that_does_not_expand_whose_field_a_form_sets() {
    FieldReader::beside("eval_untyped_set", UNTYPED_FIELD, SETTER).assert_reaches_the_struct();
}

#[test]
fn eval_notes_a_struct_that_does_not_expand_once_beside_a_setter_of_its_field() {
    FieldReader::beside("eval_untyped_set_beside", UNTYPED_FIELD, SETTER).assert_adds_no_note();
}

#[test]
fn eval_reports_a_struct_that_repeats_the_field_a_form_reads() {
    FieldReader::beside("eval_repeated_read", REPEATED_FIELD, READER).assert_reaches_the_struct();
}

#[test]
fn eval_notes_a_struct_that_repeats_a_field_once_beside_its_reader() {
    let reader = FieldReader::beside("eval_repeated_beside", REPEATED_FIELD, READER);
    assert_snapshot!(reader.evaluation.transcript("(g 1)"));
}

#[test]
fn eval_reports_a_struct_whose_field_lost_its_colon() {
    let reader = "(defn k (p)\n  (:y p))";
    FieldReader::beside("eval_unmarked_read", UNMARKED_FIELD, reader).assert_reaches_the_struct();
}

#[test]
fn eval_reports_a_struct_that_no_longer_names_the_field_a_form_reads() {
    FieldReader::beside("eval_unnamed_read", MISSING_FIELD, READER).assert_reaches_the_struct();
}

#[test]
fn eval_reports_a_struct_that_does_not_expand_whose_field_a_bound_names() {
    let bound = "(type k (where ((a (has :x int))) (fn (a) int)))\n(defn k (p) 1)";
    FieldReader::beside("eval_untyped_bound", UNTYPED_FIELD, bound).assert_reaches_the_struct();
}

#[test]
fn eval_reports_a_struct_that_does_not_expand_whose_field_a_place_names() {
    let place = "(defn k (p)\n  (set! (:x p) 2))";
    FieldReader::beside("eval_untyped_place", UNTYPED_FIELD, place).assert_reaches_the_struct();
}

#[test]
fn eval_reports_a_use_of_a_missing_module_whose_struct_a_form_reads() {
    let failed = "(use shapse ->point)";
    FieldReader::beside("eval_missing_struct_read", failed, READER).assert_reaches_the_struct();
}

#[test]
fn eval_notes_a_use_of_a_missing_module_once_beside_a_reader_of_its_struct() {
    let failed = "(use shapse ->point)";
    FieldReader::beside("eval_missing_struct_beside", failed, READER).assert_adds_no_note();
}

#[test]
fn eval_reports_a_use_of_a_missing_export_whose_struct_a_form_reads() {
    let failed = "(use shapes ->point nosuch)";
    FieldReader::beside("eval_missing_export_read", failed, READER).assert_reaches_the_struct();
}

#[test]
fn eval_notes_a_use_of_a_missing_export_once_beside_a_reader_of_its_struct() {
    let failed = "(use shapes ->point nosuch)";
    FieldReader::beside("eval_missing_export_beside", failed, READER).assert_adds_no_note();
}

#[test]
fn eval_runs_a_reader_of_a_field_that_a_sound_struct_also_declares() {
    let structs = format!("{UNTYPED_FIELD}\n(defstruct dot :x int)");
    let reader = FieldReader::beside("eval_shared_field", &structs, READER);
    let outcome = reader.evaluation.outcome("(k (->dot :x 4))");
    assert_eq!(outcome.assert_exit_code(0).stdout(), "4\n");
}

#[test]
fn eval_reports_a_struct_that_does_not_expand_whose_field_a_later_step_names() {
    let setter = "(defn k (p)\n  (assoc-in p (0 :x) 2))";
    FieldReader::beside("eval_untyped_step", UNTYPED_FIELD, setter).assert_reaches_the_struct();
}

#[test]
fn eval_reports_a_call_of_a_missing_macro_whose_field_a_form_reads() {
    let call = "(record point :x int)";
    FieldReader::beside("eval_missing_macro_field", call, READER).assert_reaches_the_struct();
}

#[test]
fn eval_notes_a_failed_struct_that_writes_other_fields_than_a_form_reads() {
    let structures = "(defstruct point :x int :y)\n(defstruct size :z int :w)";
    FieldReader::beside("eval_other_struct", structures, READER).assert_leaves_notes(1);
}

#[test]
fn eval_notes_failed_definitions_that_declare_no_field_beside_a_reader() {
    let definitions = "(def f 1 2)\n(defn h (x)\n  (let))\n(defenum 3 red blue)";
    FieldReader::beside("eval_fieldless", definitions, READER).assert_leaves_notes(3);
}
