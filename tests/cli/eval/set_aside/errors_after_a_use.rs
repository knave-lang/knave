use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const UNREACHED: &str = "(g 1)";
const SOUND_FORM: &str = "(defn g (x)\n  (* x 2))\n";
const SHAPES: &str = "(export sized twice-sized square ->square)\n(deftrait sized\n  (area (fn ((ref self)) int)))\n(deftrait (twice-sized sized)\n  (twice-area (fn ((ref self)) int)))\n(defstruct square :side int)\n(derive square clone)\n";
const USE_OF_SHAPES: &str = "(use shapes sized twice-sized square ->square)\n";

struct LaterError;

impl LaterError {
    fn beside_library(name: &str, uses: &str, form: &str) -> Evaluation {
        Evaluation::beside_library(name, &format!("{uses}\n{form}{SOUND_FORM}"))
    }

    fn beside_an_unexpanded(name: &str, library: &str) -> Evaluation {
        let form = "(defn f (x)\n  (+ x \"one\"))\n";
        Self::beside_library(name, "(use library side)", form).with_file("library.knv", library)
    }

    fn by_removal(name: &str) -> Evaluation {
        let form = "(def nothing none)\n(defn f ()\n  (+ (unwrap-or nothing 1) \"one\"))\n(defn absent ()\n  nothing)\n";
        Self::beside_library(name, "(use library side)", form)
    }

    fn of_ownership(name: &str) -> Evaluation {
        let form = "(defn moved ()\n  (local grid (vec 1 2))\n  (local next (assoc grid 0 3))\n  (println (at next 0) \" \" (at grid 0)))\n";
        Self::beside_library(name, "(use library thing)", form)
    }

    fn by_lost_impl(name: &str, lost: &str, form: &str) -> Evaluation {
        let uses = format!("{USE_OF_SHAPES}(use library side)");
        let library = format!(
            "{USE_OF_SHAPES}(export side)\n(def side 3)\n{lost}\n(defn thing (x)\n  (+ x \"one\"))\n"
        );
        Self::beside_library(name, &uses, form)
            .with_file("shapes.knv", SHAPES)
            .with_file("library.knv", &library)
    }

    fn by_lost_area(name: &str) -> Evaluation {
        let lost = "(impl sized int\n  (area (self) 70))";
        Self::by_lost_impl(name, lost, "(defn k ()\n  (area 5))\n")
    }

    fn by_lost_copy(name: &str, form: &str) -> Evaluation {
        Self::by_lost_impl(name, "(impl copy square)", form)
    }

    fn assert_stops_only(evaluation: &Evaluation, forms: &str) {
        assert_eq!(evaluation.transcript(forms), evaluation.check());
        let outcome = evaluation.outcome(UNREACHED);
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), "2\n");
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
    }
}

const UNEXPANDED_HELPER: &str = "(export side)\n(def side 3)\n(defn helper (x)\n  (missing x))\n";
const MISSING_EXPORT: &str = "(export side nosuch)\n(def side 3)\n";

#[test]
fn a_reached_type_error_stands_beside_a_library_that_does_not_expand() {
    let evaluation = LaterError::beside_an_unexpanded("eval_later_type_error", UNEXPANDED_HELPER);
    assert_snapshot!(evaluation.transcript("(f 1)"));
}

#[test]
fn an_unreached_type_error_gets_a_note_beside_a_library_that_does_not_expand() {
    let evaluation = LaterError::beside_an_unexpanded("eval_later_type_note", UNEXPANDED_HELPER);
    assert_snapshot!(evaluation.transcript(UNREACHED));
}

#[test]
fn a_reached_type_error_stands_beside_a_library_that_exports_a_missing_name() {
    let evaluation = LaterError::beside_an_unexpanded("eval_later_export_error", MISSING_EXPORT);
    assert_snapshot!(evaluation.transcript("(f 1)"));
}

#[test]
fn an_unreached_type_error_gets_a_note_beside_a_library_that_exports_a_missing_name() {
    let evaluation = LaterError::beside_an_unexpanded("eval_later_export_note", MISSING_EXPORT);
    assert_snapshot!(evaluation.transcript(UNREACHED));
}

#[test]
fn a_reached_value_that_a_removal_leaves_untyped_reports_its_own_error() {
    let evaluation = LaterError::by_removal("eval_later_removal_error");
    assert_snapshot!(evaluation.transcript("(absent)"));
}

#[test]
fn an_unreached_value_that_a_removal_leaves_untyped_gets_a_note() {
    let evaluation = LaterError::by_removal("eval_later_removal_note");
    assert_snapshot!(evaluation.transcript(UNREACHED));
}

#[test]
fn a_reached_ownership_error_reports_its_own_error() {
    let evaluation = LaterError::of_ownership("eval_later_ownership_error");
    assert_snapshot!(evaluation.transcript("(moved)"));
}

#[test]
fn an_unreached_ownership_error_gets_a_note() {
    let evaluation = LaterError::of_ownership("eval_later_ownership_note");
    assert_snapshot!(evaluation.transcript(UNREACHED));
}

#[test]
fn a_form_that_lost_an_impl_stops_for_the_error_of_the_library() {
    let evaluation = LaterError::by_lost_area("eval_later_impl");
    LaterError::assert_stops_only(&evaluation, "(k)");
}

#[test]
fn an_evaluated_definition_that_lost_an_impl_stops_for_the_error_of_the_library() {
    let evaluation = LaterError::by_lost_area("eval_later_impl_definition");
    let transcript = evaluation.transcript_at("3", "1", "(defn k ()\n  (area 5))");
    assert_eq!(transcript, evaluation.check());
}

#[test]
fn a_type_that_lost_a_supertrait_stops_for_the_error_of_the_library() {
    let evaluation = LaterError::by_lost_impl(
        "eval_later_supertrait",
        "(impl sized int\n  (area (self) 70))",
        "(impl twice-sized int\n  (twice-area (self) 140))\n",
    );
    LaterError::assert_stops_only(&evaluation, "(twice-area 5)");
}

#[test]
fn a_derive_that_lost_the_impl_of_a_field_stops_for_the_error_of_the_library() {
    let form = "(defstruct frame :edge square)\n(derive frame clone copy)\n(defn k ()\n  (->frame (->square 1)))\n";
    let evaluation = LaterError::by_lost_copy("eval_later_derive", form);
    LaterError::assert_stops_only(&evaluation, "(k)");
}

#[test]
fn a_result_that_lost_its_copy_stops_for_the_error_of_the_library() {
    let form = "(type k (fn ((ref square)) square))\n(defn k (shape)\n  shape)\n";
    let evaluation = LaterError::by_lost_copy("eval_later_mismatch", form);
    LaterError::assert_stops_only(&evaluation, "(k (ref (->square 1)))");
}

#[test]
fn a_clause_that_lost_its_impl_stops_for_the_error_of_the_library() {
    let evaluation = LaterError::by_lost_impl(
        "eval_later_clause",
        "(impl sized int\n  (area (self) 70))",
        "(def pick\n  (rust \"std::cmp::max({0}, {1})\"\n    (where ((a sized)) (fn (a a) a))\n    (int \"std::cmp::min({0}, {1})\")))\n(defn k ()\n  (pick 5 6))\n",
    );
    LaterError::assert_stops_only(&evaluation, "(k)");
}

#[test]
fn a_lost_impl_beside_an_error_of_another_code_stops_for_the_error_of_the_library() {
    let evaluation = LaterError::by_lost_impl(
        "eval_later_two_codes",
        "(impl sized int\n  (area (self) 70))\n(defn helper (x)\n  (missing x))",
        "(defn k ()\n  (area 5))\n(defn edge ()\n  (:edge (->square 1)))\n",
    );
    LaterError::assert_stops_only(&evaluation, "(println (k) (edge))");
}

#[test]
fn a_broken_definition_keeps_its_note_beside_a_later_type_error() {
    let evaluation = Evaluation::of(
        "eval_later_beside_definition",
        "(defn broken (x)\n  (missing x))\n(defn f (x)\n  (+ x \"one\"))\n",
    );
    assert_snapshot!(evaluation.transcript("(f 1)"));
}
