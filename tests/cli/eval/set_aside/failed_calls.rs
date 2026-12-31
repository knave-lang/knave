use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const UNWRITTEN: &str = "(defn g (x)\n  (* x 3))\n";
const HALF: &str = "(defn f (x)\n  (/ x 2))";
const MAKER: &str = "(defrule mk-inc (() (defn inc (x) (* x 10))))";
const SIGNER: &str = "(defn f (x)\n  (/ x 2))\n(defrule sig ((t) (type f (fn (t) t))))";
const SIZER: &str = "(deftrait sized\n  (area (fn ((ref self)) int)))\n(defrule size-as ((n) (impl sized int (area (self) n))))";
const SHOWER: &str =
    "(defrule show-as ((text) (impl show point (write-form (self out) (write-form text out)))))";
const POINT: &str = "(defstruct point :x int)\n(defn mk () (->point 2))";
const FAILED_WRITERS: [(&str, &str); 3] = [
    ("eval_show_number", "(show point (p) 3)"),
    ("eval_show_no_body", "(show point (p))"),
    ("eval_display_no_parameter", "(display point)"),
];
const POINTS: &str = "(export point mk)\n(defstruct point :x int)\n(defn mk () (->point 2))\n";

struct FailedCall {
    evaluation: Evaluation,
}

impl FailedCall {
    fn beside(sound: &str, name: &str, call: &str) -> Self {
        let module = format!("{sound}\n{call}\n{UNWRITTEN}");
        let shows = format!("(use points point)\n(export show-as)\n{SHOWER}\n");
        let evaluation = Evaluation::of(name, &module)
            .with_file("points.knv", POINTS)
            .with_file("shows.knv", &shows);
        Self { evaluation }
    }

    fn in_a_library(name: &str, library: &str) -> Self {
        let module = Self::beside("(use makers side)", name, "");
        let library = format!("(export side)\n(def side 3)\n{library}\n");
        Self {
            evaluation: module.evaluation.with_file("makers.knv", &library),
        }
    }

    fn assert_stops_every_form(&self, user: &str) {
        for forms in [user, "(g 1)", "(* 3 2)"] {
            assert_eq!(self.evaluation.transcript(forms), self.evaluation.check());
        }
        self.evaluation.outcome(user).assert_exit_code(1);
    }

    fn assert_stops_no_form(&self) {
        let outcome = self.evaluation.outcome("(g 1)");
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), "3\n");
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
    }
}

#[test]
fn a_call_with_a_part_too_many_stops_every_form() {
    FailedCall::beside(MAKER, "eval_call_extra", "(mk-inc 1)").assert_stops_every_form("(inc 5)");
}

#[test]
fn a_misspelled_call_stops_every_form() {
    FailedCall::beside(MAKER, "eval_call_misspelled", "(mk-icn)")
        .assert_stops_every_form("(inc 5)");
}

#[test]
fn a_failed_call_that_would_write_a_signature_stops_every_form() {
    FailedCall::beside(SIGNER, "eval_call_sig", "(sig)").assert_stops_every_form("(f 5)");
}

#[test]
fn a_failed_call_that_would_write_an_impl_stops_every_form() {
    let sound = format!("{SIZER}\n(defn k () (area 5))");
    FailedCall::beside(&sound, "eval_call_size", "(size-as)").assert_stops_every_form("(k)");
}

#[test]
fn a_failed_call_that_would_write_an_impl_of_an_imported_type_stops_every_form() {
    let sound = format!("(use points point mk)\n{SHOWER}");
    FailedCall::beside(&sound, "eval_call_show", "(show-as)").assert_stops_every_form("(mk)");
}

#[test]
fn a_failed_call_of_an_imported_macro_stops_every_form() {
    let sound = "(use points mk)\n(use shows show-as)";
    FailedCall::beside(sound, "eval_call_imported", "(show-as)").assert_stops_every_form("(mk)");
}

#[test]
fn a_failed_show_or_display_stops_every_form() {
    for (name, call) in FAILED_WRITERS {
        FailedCall::beside(POINT, &format!("{name}_own"), call).assert_stops_every_form("(mk)");
    }
}

#[test]
fn a_failed_show_or_display_of_an_imported_type_stops_every_form() {
    for (name, call) in FAILED_WRITERS {
        FailedCall::beside("(use points point mk)", &format!("{name}_imported"), call)
            .assert_stops_every_form("(mk)");
    }
}

#[test]
fn a_failed_show_or_display_in_a_library_stops_every_form() {
    for (name, call) in FAILED_WRITERS {
        let library = format!("(use points point)\n{call}");
        FailedCall::in_a_library(&format!("{name}_library"), &library)
            .assert_stops_every_form("(* 5 2)");
    }
}

#[test]
fn a_failed_show_or_display_that_a_macro_writes_stops_every_form() {
    for (name, call) in FAILED_WRITERS {
        let rule = format!("{POINT}\n(defrule write (() {call}))");
        FailedCall::beside(&rule, &format!("{name}_written"), "(write)")
            .assert_stops_every_form("(mk)");
    }
}

#[test]
fn a_show_with_an_error_in_its_body_stops_only_the_users_of_its_type() {
    let call = "(show point (p)\n  (->point :x nosuch))";
    let failed = FailedCall::beside(POINT, "eval_show_body", call);
    failed.assert_stops_no_form();
    assert_eq!(
        failed.evaluation.transcript("(mk)"),
        failed.evaluation.check()
    );
}

#[test]
fn a_failed_call_of_a_prelude_macro_around_a_definition_stops_every_form() {
    for (name, call) in [
        (
            "eval_around_steps",
            "(with-macro-steps (type f (fn (float) float)))",
        ),
        ("eval_around_thread", "(->)"),
        ("eval_around_thread_last", "(->>)"),
        ("eval_around_try_thread", "(try->)"),
        ("eval_around_let", "(let (y) (type f (fn (float) float)))"),
        (
            "eval_around_let_try",
            "(let-try (y) (type f (fn (float) float)))",
        ),
        (
            "eval_around_let_match",
            "(let-match (y) (type f (fn (float) float)))",
        ),
        ("eval_around_cond", "(cond)"),
    ] {
        FailedCall::beside(HALF, name, call).assert_stops_every_form("(f 5)");
    }
}

#[test]
fn a_misspelled_impl_of_a_misspelled_trait_and_type_stops_every_form() {
    let sound = "(use points point mk)";
    let call = "(imp shw pont\n  (write-form (self out) (write-form \"P\" out)))";
    FailedCall::beside(sound, "eval_call_imp", call).assert_stops_every_form("(mk)");
}

#[test]
fn a_misspelled_type_stops_every_form() {
    FailedCall::beside(HALF, "eval_call_tpye", "(tpye f (fn (float) float))")
        .assert_stops_every_form("(f 5)");
}

#[test]
fn a_misspelled_definer_stops_every_form() {
    FailedCall::beside(HALF, "eval_call_defnn", "(defnn h (x)\n  x)")
        .assert_stops_every_form("(f 5)");
}

#[test]
fn a_misspelled_type_in_a_do_stops_every_form() {
    let call = "(do\n  (tpye f (fn (float) float))\n  (defn h (x) x))";
    FailedCall::beside(HALF, "eval_call_in_do", call).assert_stops_every_form("(f 5)");
}

#[test]
fn a_call_whose_macro_writes_no_definition_stops_every_form() {
    for (name, rule) in [
        ("eval_call_atom", "(defrule mk ((name) 3))"),
        ("eval_call_function", "(defrule mk ((name) (inc name)))"),
        ("eval_call_when", "(defrule mk ((name) (when name)))"),
        (
            "eval_call_spliced",
            "(defrule mk ((name) (do 3 (defn two () 2))))",
        ),
    ] {
        FailedCall::beside(rule, name, "(mk inc)").assert_stops_every_form("(inc 5)");
    }
}

#[test]
fn a_call_of_a_macro_whose_own_code_fails_stops_every_form() {
    let sound = "(use code fail)\n(use prelude/macros defmacro)\n(defmacro mk (name)\n  (fail \"no\" name \"help\"))";
    FailedCall::beside(sound, "eval_call_code", "(mk inc)").assert_stops_every_form("(inc 5)");
}

#[test]
fn a_call_that_expands_without_end_stops_every_form() {
    let sound = "(defrule again ((x) (again x)))";
    FailedCall::beside(sound, "eval_call_endless", "(again 1)").assert_stops_every_form("(inc 5)");
}

#[test]
fn a_call_that_nests_a_do_without_end_stops_every_form() {
    let sound = "(defrule again ((x) (do (again x))))";
    FailedCall::beside(sound, "eval_call_nesting", "(again 1)").assert_stops_every_form("(inc 5)");
}

#[test]
fn a_definition_in_a_list_of_its_own_stops_every_form() {
    FailedCall::beside("", "eval_call_doubled", "((defn inc (x) (* x 10)))")
        .assert_stops_every_form("(inc 5)");
}

#[test]
fn a_call_of_a_macro_that_does_not_expand_reports_the_macro() {
    let sound = "(defmacro mk (name)\n  (let))";
    FailedCall::beside(sound, "eval_call_broken", "(mk inc)").assert_stops_every_form("(inc 5)");
}

#[test]
fn a_call_of_a_malformed_macro_reports_the_macro() {
    FailedCall::beside("(defmacro mk)", "eval_call_malformed", "(mk inc)")
        .assert_stops_every_form("(inc 5)");
}

#[test]
fn a_call_above_its_macro_stops_every_form() {
    let call = format!("(mk-inc)\n{MAKER}");
    FailedCall::beside("", "eval_call_above_sound", &call).assert_stops_every_form("(inc 5)");
}

#[test]
fn a_call_above_its_malformed_macro_stops_every_form() {
    let call = "(mk inc)\n(defmacro mk)";
    let failed = FailedCall::beside("", "eval_call_above", call);
    let outcome = failed.evaluation.outcome("(g 1)");
    assert_eq!(outcome.assert_exit_code(1).stdout(), "");
}

#[test]
fn a_call_of_a_macro_with_a_broken_helper_reports_the_helper_and_notes_the_rest() {
    let sound = "(defn helper (x)\n  (let))\n(defn unused (x)\n  (let))\n(defmacro mk (name)\n  (helper name))";
    let failed = FailedCall::beside(sound, "eval_call_helper", "(mk inc)");
    assert_snapshot!(failed.evaluation.transcript("(g 1)"));
}

#[test]
fn a_failed_call_leaves_a_note_for_each_other_failed_form() {
    let sound = format!("{MAKER}\n(defn unused (x)\n  (let))");
    let failed = FailedCall::beside(&sound, "eval_call_beside_failed", "(mk-inc 1)");
    assert_snapshot!(failed.evaluation.transcript("(inc 5)"));
}

#[test]
fn a_misspelled_call_in_a_library_stops_every_form() {
    let library = format!("{MAKER}\n(mk-icn)");
    FailedCall::in_a_library("eval_call_library", &library).assert_stops_every_form("(inc 5)");
}

#[test]
fn a_call_with_a_part_too_many_in_a_library_stops_every_form() {
    let library = format!("{MAKER}\n(mk-inc 1)");
    FailedCall::in_a_library("eval_call_library_extra", &library)
        .assert_stops_every_form("(inc 5)");
}

#[test]
fn a_misspelled_call_in_a_library_leaves_a_note_for_a_failed_function_of_the_module() {
    let module = "(use makers side)\n(defn h (x)\n  (let))";
    let library = "(export side)\n(def side 3)\n(mk-icn)\n";
    let failed = FailedCall::beside(module, "eval_call_library_beside", "");
    let evaluation = failed.evaluation.with_file("makers.knv", library);
    let outcome = evaluation.outcome("(h 1)");
    let notes = outcome.stderr();
    outcome.assert_exit_code(1);
    assert_eq!(notes.matches("`eval` set aside `h`").count(), 1, "{notes}");
}

#[test]
fn a_call_of_a_malformed_macro_beside_another_failed_call_reports_both_causes() {
    let calls = "(mk inc)\n(mk-icn)";
    FailedCall::beside("(defmacro mk (name)\n  (let))", "eval_two_causes", calls)
        .assert_stops_every_form("(inc 5)");
}

#[test]
fn a_call_of_a_malformed_macro_beside_a_failed_library_reports_both_causes() {
    let module = "(use makers side)\n(defmacro mk (name)\n  (let))";
    let library = "(export side)\n(def side 3)\n(mk-icn)\n";
    let failed = FailedCall::beside(module, "eval_library_cause", "(mk inc)");
    let evaluation = failed.evaluation.with_file("makers.knv", library);
    FailedCall { evaluation }.assert_stops_every_form("(inc 5)");
}

#[test]
fn a_definer_that_eval_can_read_no_name_of_stops_every_form() {
    for (name, call) in [
        ("eval_nameless_defn", "(defn)"),
        ("eval_nameless_parameters", "(defn (x)\n  (* x 10))"),
        ("eval_nameless_keyword", "(defn :inc (x)\n  (* x 10))"),
        ("eval_nameless_struct", "(defstruct 3 :x int)"),
        ("eval_nameless_enum", "(defenum 3 red blue)"),
        ("eval_nameless_trait", "(deftrait)"),
        ("eval_nameless_type", "(deftype 3 option)"),
        ("eval_nameless_rule", "(defrule)"),
        ("eval_nameless_macro", "(defmacro 3 (x) x)"),
    ] {
        FailedCall::beside("", name, call).assert_stops_every_form("(inc 5)");
    }
}

#[test]
fn a_kernel_definition_without_a_name_stops_every_form() {
    FailedCall::beside("", "eval_nameless_def", "(def 3 inc)").assert_stops_every_form("(inc 5)");
    FailedCall::beside("", "eval_empty_def", "(def)").assert_stops_every_form("(inc 5)");
    for (word, call) in [
        ("enum", "(enum 3 red)"),
        ("struct", "(struct 3 (x int))"),
        ("trait", "(trait 3)"),
        ("rust-trait", "(rust-trait 3 \"std::fmt::Debug\")"),
        ("rust-type", "(rust-type 3 \"std::any::TypeId\")"),
    ] {
        let name = format!("eval_nameless_kernel_{word}");
        FailedCall::beside(&format!("(use kernel {word})"), &name, call)
            .assert_stops_every_form("(inc 5)");
    }
}

#[test]
fn a_failed_form_whose_name_eval_can_read_does_not_stop_the_users_of_other_names() {
    for (name, call) in [
        ("eval_known_defn", "(defn h x\n  (g x))"),
        ("eval_known_short", "(defn h)"),
        ("eval_known_typed_short", "(defn (h int))"),
        ("eval_known_typed", "(defn (h nosuch)\n  1)"),
        ("eval_known_struct", "(defstruct (h a b) :x)"),
        ("eval_known_def", "(def h 1 2)"),
        ("eval_known_typed_def", "(def (h int) 1 2)"),
        ("eval_known_enum", "(defenum (h a) 3)"),
        ("eval_known_trait", "(deftrait h 3)"),
    ] {
        FailedCall::beside("", name, call).assert_stops_no_form();
    }
}

#[test]
fn a_malformed_kernel_form_that_takes_no_name_stops_no_form() {
    for (word, call) in [
        ("export", "(export 3)"),
        ("impl", "(impl 3)"),
        ("mismatch-help", "(mismatch-help 3)"),
        ("text-view", "(text-view 3 \"x\")"),
        ("type", "(type 3 int)"),
    ] {
        let name = format!("eval_takes_no_name_{word}");
        FailedCall::beside(&format!("(use kernel {word})"), &name, call).assert_stops_no_form();
    }
}

#[test]
fn a_malformed_def_is_a_note_beside_a_missing_name_in_its_value() {
    let failed = FailedCall::beside("", "eval_def_value", "(def h zed 2)");
    let outcome = failed.evaluation.outcome("(zed 1)");
    let notes = outcome.stderr();
    outcome.assert_exit_code(1);
    assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
}

#[test]
fn a_malformed_kernel_form_does_not_stop_the_users_of_a_name_inside_its_types() {
    let call = "(trait h\n  (area (fn (g) g))\n  3)";
    FailedCall::beside("(use kernel trait)", "eval_known_kernel", call).assert_stops_no_form();
}

#[test]
fn a_call_whose_macro_writes_a_malformed_definition_stops_no_other_name() {
    let sound = "(defrule make ((name used) (def name 1 (used 1))))";
    FailedCall::beside(sound, "eval_known_by_macro", "(make h g)").assert_stops_no_form();
}

#[test]
fn a_call_whose_macro_writes_a_mistyped_definition_stops_no_other_name() {
    let sound = "(defrule make ((name used) (defn name () (+ 1 \"one\" (used 1)))))";
    FailedCall::beside(sound, "eval_mistyped_by_macro", "(make h g)").assert_stops_no_form();
}

#[test]
fn a_failed_call_of_a_prelude_macro_that_defines_nothing_stops_no_form() {
    for (name, call) in [
        ("eval_failed_when", "(when g)"),
        ("eval_empty_when", "(when)"),
        ("eval_failed_module", "(module 3)"),
        ("eval_failed_deftest", "(deftest)"),
    ] {
        FailedCall::beside(HALF, name, call).assert_stops_no_form();
    }
}

#[test]
fn a_form_at_the_top_level_that_calls_no_macro_stops_no_form() {
    for (name, call) in [
        ("eval_top_level_call", "(f (f 1))"),
        ("eval_top_level_number", "5"),
        ("eval_top_level_name", "inc"),
        ("eval_top_level_empty", "()"),
    ] {
        FailedCall::beside(HALF, name, call).assert_stops_no_form();
    }
}

#[test]
fn a_call_above_the_function_that_it_calls_stops_no_form() {
    FailedCall::beside("", "eval_call_above_function", "(g 1)").assert_stops_no_form();
}

#[test]
fn a_macro_call_that_fails_inside_a_function_breaks_only_the_function() {
    let call = "(defn h ()\n  (mk-inc 1))\n(defn i (x)\n  (inc x))";
    let failed = FailedCall::beside(MAKER, "eval_call_in_function", call);
    failed.assert_stops_no_form();
    assert_eq!(
        failed.evaluation.transcript("(h)"),
        failed.evaluation.check()
    );
}
