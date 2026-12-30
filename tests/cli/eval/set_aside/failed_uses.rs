use crate::eval::set_aside::evaluation::Evaluation;
use crate::support::snapshots::assert_snapshot;

const TRAIT_USERS: &str = "(use tr big)\n(defn j () (inc 5))\n(defn k () (huge 5))\n";
const MODULE_FORM: &str = "(defn g (x)\n  (* x 2))\n";
const BIG: &str = "(deftrait big (inc (fn ((ref self)) int)) (huge (fn ((ref self)) int)))";
const IMPL_OF_BIG: &str = "(impl big int (inc (self) 70) (huge (self) 9))";

struct FailedUse {
    evaluation: Evaluation,
}

impl FailedUse {
    fn of_a_trait(name: &str, library: &str) -> Self {
        Self::beside(name, TRAIT_USERS, library)
    }

    fn beside(name: &str, module: &str, library: &str) -> Self {
        let module = format!("{module}{MODULE_FORM}");
        let evaluation = Evaluation::of(name, &module)
            .with_file("tr.knv", library)
            .with_file("shapes.knv", "(export area)\n(defn area (n) (* n 3))\n");
        Self { evaluation }
    }

    fn assert_stops_every_form(&self, title: &str) {
        for forms in ["(inc 5)", "(j)", "(huge 5)", "(k)", "(g 1)", "(* 3 2)"] {
            self.assert_stops(forms, title);
        }
    }

    fn assert_stops(&self, forms: &str, title: &str) {
        let outcome = self.evaluation.outcome(forms);
        let refusal = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(1).stdout(), "", "{forms}");
        assert!(refusal.contains(title), "{forms}: {refusal}");
        assert!(!refusal.contains("<eval>"), "{forms}: {refusal}");
    }

    fn assert_prints(&self, forms: &str, value: &str) {
        let outcome = self.evaluation.outcome(forms);
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), value, "{notes}");
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
    }
}

#[test]
fn a_use_of_a_missing_module_stops_every_form() {
    let module = TRAIT_USERS.replace("(use tr big)", "(use trr big)");
    let failed = FailedUse::beside("eval_use_missing_module", &module, "");
    failed.assert_stops_every_form("error[L0204]: cannot find module `trr`");
}

#[test]
fn a_use_of_a_module_with_an_unclosed_list_stops_every_form() {
    let library = format!("(export big)\n{BIG}\n(impl big int (inc (self) 70)");
    let failed = FailedUse::of_a_trait("eval_use_unclosed_list", &library);
    failed.assert_stops_every_form("error[L0101]");
}

#[test]
fn a_use_of_a_missing_export_stops_every_form() {
    let library = format!("{BIG}\n{IMPL_OF_BIG}\n");
    let failed = FailedUse::of_a_trait("eval_use_missing_export", &library);
    failed.assert_stops_every_form("error[L0205]");
}

#[test]
fn a_use_of_a_trait_that_does_not_expand_stops_every_form() {
    let malformed = BIG.replace("(deftrait big", "(deftrait big 3");
    let library = format!("(export big)\n{malformed}\n{IMPL_OF_BIG}\n");
    let failed = FailedUse::of_a_trait("eval_use_malformed_trait", &library);
    failed.assert_stops_every_form("error[");
}

#[test]
fn a_use_of_a_trait_with_an_unknown_type_in_a_method_stops_every_form() {
    let mistyped = BIG.replace("int)))", "intt)))");
    let library = format!("(export big)\n{mistyped}\n{IMPL_OF_BIG}\n");
    let failed = FailedUse::of_a_trait("eval_use_mistyped_method", &library);
    failed.assert_stops_every_form("error[L0201]: cannot find type `intt`");
}

#[test]
fn a_malformed_use_stops_every_form() {
    for (name, written) in [
        ("eval_use_without_a_module", "(use)\n"),
        ("eval_use_number", "(use shapes 3 g)\n"),
        ("eval_use_listed", "(use shapes (inc))\n"),
    ] {
        let failed = FailedUse::beside(name, written, "");
        failed.assert_stops("(g 1)", "error[L0210]: malformed `use`");
        failed.assert_stops("(inc 1)", "error[L0210]: malformed `use`");
    }
}

#[test]
fn a_failed_use_stops_a_form_that_uses_a_name_of_a_sound_use() {
    let module = "(use shapes area)\n(use trr big)\n";
    let failed = FailedUse::beside("eval_use_beside_sound", module, "");
    failed.assert_stops("(area 5)", "error[L0204]: cannot find module `trr`");
}

#[test]
fn a_failed_use_in_a_library_stops_every_form() {
    let library = "(use trr big)\n(export side)\n(def side 3)\n";
    let failed = FailedUse::beside("eval_use_in_a_library", "(use tr side)\n", library);
    failed.assert_stops("(g 1)", "error[L0204]: cannot find module `trr`");
}

#[test]
fn a_failed_definition_of_a_prelude_name_in_a_library_stops_every_form() {
    let library = "(export inc)\n(defn inc)\n";
    let failed = FailedUse::beside("eval_use_failed_prelude_name", "(use tr inc)\n", library);
    failed.assert_stops("(g 1)", "error[L0376]");
}

#[test]
fn a_library_that_defines_an_imported_name_again_stops_every_form() {
    let library = "(use sound area)\n(export area)\n(defn area (x) (+ x 40))\n";
    let mut failed = FailedUse::beside("eval_use_repeated_name", "(use tr area)\n", library);
    let sound = "(export area)\n(defn area (n) (* n 3))\n";
    failed.evaluation = failed.evaluation.with_file("sound.knv", sound);
    failed.assert_stops("(g 1)", "error[L0203]: `area` is defined more than once");
}

#[test]
fn a_failed_definition_of_the_same_name_in_another_library_leaves_a_note() {
    let module = "(use tr area)\n(use other side)\n";
    let library = "(export area)\n(defn area (n) (* n 3))\n";
    let mut failed = FailedUse::beside("eval_use_unrelated_name", module, library);
    let other = "(export side)\n(def side 3)\n(defn area)\n";
    failed.evaluation = failed.evaluation.with_file("other.knv", other);
    failed.assert_prints("(g 1)", "2\n");
}

#[test]
fn a_use_of_a_macro_that_does_not_expand_stops_every_form() {
    let library = "(export twice)\n(defmacro twice (x)\n  (let))\n";
    let failed = FailedUse::beside("eval_use_failed_macro", "(use tr twice)\n", library);
    failed.assert_stops("(g 1)", "error[");
}

#[test]
fn a_definition_that_does_not_expand_and_that_no_use_names_leaves_a_note() {
    let library = "(export side)\n(def side 3)\n(defn helper (x)\n  (missing x))\n";
    let failed = FailedUse::beside("eval_use_beside_failed", "(use tr side)\n", library);
    failed.assert_prints("(g 1)", "2\n");
}

#[test]
fn a_mistyped_function_of_a_library_stops_only_the_forms_that_reach_it() {
    let library = format!("(export big)\n{BIG}\n{IMPL_OF_BIG}\n(def side (+ 1 \"one\"))\n");
    let failed = FailedUse::of_a_trait("eval_use_mistyped_library", &library);
    failed.assert_prints("(g 1)", "2\n");
    failed.assert_stops("(j)", "error[L0401]");
}

#[test]
fn a_use_of_a_name_that_the_module_defines_leaves_a_note() {
    let module = format!("(defn huge (x) x)\n{TRAIT_USERS}");
    let library = format!("(export big)\n{BIG}\n{IMPL_OF_BIG}\n");
    let failed = FailedUse::beside("eval_use_defined_name", &module, &library);
    failed.assert_prints("(g 1)", "2\n");
}

#[test]
fn a_use_that_repeats_one_method_of_a_trait_stops_the_users_of_the_others() {
    let module = "(defn inc (x) x)\n(use tr big)\n";
    let library = format!("(export big)\n{}\n", BIG.replace("huge", "dec"));
    let failed = FailedUse::beside("eval_use_repeated_method", module, &library);
    failed.assert_stops("(dec 5)", "error[L0203]: `inc` is defined more than once");
}

#[test]
fn a_failed_use_leaves_a_note_for_each_other_failed_form() {
    let module = "(use trr big)\n(defn f (x)\n  (let))\n";
    let failed = FailedUse::beside("eval_use_beside_failed_form", module, "");
    assert_snapshot!(failed.evaluation.transcript("(g \"one\")"));
}

#[test]
fn a_form_that_loses_an_impl_of_a_mistyped_library_reports_the_library() {
    let library = format!("(export big)\n{BIG}\n");
    let module = "(use tr big)\n(use impls side)\n(defn k () (inc 5))\n(defn j () (k))\n";
    let impls = format!("(use tr big)\n(export side)\n(def side (+ 1 \"one\"))\n{IMPL_OF_BIG}\n");
    let mut failed = FailedUse::beside("eval_use_lost_impl", module, &library);
    failed.evaluation = failed.evaluation.with_file("impls.knv", &impls);
    failed.assert_prints("(g 1)", "2\n");
    failed.assert_stops("(j)", "error[L0401]");
}

#[test]
fn a_use_without_names_of_a_module_that_cannot_be_read_stops_every_form() {
    let library = "(export side)\n(def side 3)\n(defn oops (x)\n";
    let failed = FailedUse::beside("eval_use_unread_nameless", "(use tr)\n", library);
    failed.assert_stops("(g 1)", "tr.knv:3:1");
}

#[test]
fn a_definition_that_fails_inside_the_macro_of_another_library_stops_every_form() {
    let library = "(use makers make)\n(export inc)\n(make inc)\n";
    let mut failed = FailedUse::beside("eval_use_failed_maker", "(use tr inc)\n", library);
    let makers = "(use prelude/macros defmacro template)\n(use code first)\n(export make)\n\
        (defmacro helper (name)\n  (first name))\n\
        (defmacro make (name)\n  (template (helper (unquote name))))\n";
    failed.evaluation = failed.evaluation.with_file("makers.knv", makers);
    failed.assert_stops("(g 1)", "tr.knv:3:1");
}

#[test]
fn a_failed_use_hides_the_unbound_names_of_a_replaced_definition() {
    let definition = "(defn k () (zork 1))";
    let module = format!("(use trr big)\n{definition}\n");
    let failed = FailedUse::beside("eval_use_beside_unbound", &module, "");
    let transcript = failed.evaluation.transcript_at("2", "1", definition);
    assert!(transcript.contains("error[L0204]: cannot find module `trr`"));
    assert!(!transcript.contains("cannot find `zork`"), "{transcript}");
}

#[test]
fn a_failed_use_that_eval_replaces_stands_beside_another_failed_use() {
    let module = "(use trr big)\n(use shapse area)\n";
    let failed = FailedUse::beside("eval_use_replaced", module, "");
    assert_snapshot!(failed.evaluation.transcript_at("1", "1", "(use trr big)"));
}
