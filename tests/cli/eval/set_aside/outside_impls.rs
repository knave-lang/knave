use crate::eval::set_aside::evaluation::Evaluation;

const UNWRITTEN: &str = "(defn g (x)\n  (* x 3))\n";
const POINTS: &str = "(export point mk)\n(defstruct point :x int)\n(defn mk () (->point 2))\n";
const SIZED_POINTS: &str = "(export point mk sized area2)\n(deftrait sized\n  (area (fn ((ref self)) int)))\n(defstruct point :x int)\n(defn area2 (p) (area p))\n(defn mk () (->point 2))\n";
const MAKERS: &str = "(use points mk)\n(export mk2)\n(defn mk2 () (mk))\n";
const ONE_USE: &str = "(use points point mk)";
const TWO_USES: &str = "(use points point)\n(use points mk)";
const ANOTHER_LIBRARY: &str = "(use points point)\n(use makers mk2)";
const MISSPELLED_SHOW: &str = "(imp show point\n  (write-form (self out) (write-form \"P\" out)))";
const MALFORMED_SHOW: &str = "(impl show point\n  (write-form (self out) (write-form nosuch out)))";
const SIZED_BY_ITS_LIBRARY: &str =
    "(use sized-points point mk sized area2)\n(defn j () (area2 (mk)))";
const OWN_SIZED: &str = "(deftrait sized\n  (area (fn ((ref self)) int)))";
const SOUND_SHOW: &str = "(impl show point\n  (write-form (self out) (write-form \"P\" out)))";
const MISTYPED: &str = "(defn thing (x)\n  (+ x \"one\"))";

struct OutsideImpl {
    evaluation: Evaluation,
}

impl OutsideImpl {
    fn beside(sound: &str, name: &str, broken: &str) -> Self {
        let evaluation = Evaluation::of(name, &format!("{sound}\n{broken}\n{UNWRITTEN}"));
        Self {
            evaluation: evaluation
                .with_file("points.knv", POINTS)
                .with_file("sized-points.knv", SIZED_POINTS)
                .with_file("makers.knv", MAKERS),
        }
    }

    fn in_a_library(name: &str, library: &str) -> Self {
        let module = Self::beside("(use points mk)", name, "(use shows side)");
        let library = format!("(use points point)\n(export side)\n(def side 3)\n{library}\n");
        Self {
            evaluation: module.evaluation.with_file("shows.knv", &library),
        }
    }

    fn assert_stops_only(&self, user: &str) {
        assert_eq!(self.evaluation.transcript(user), self.evaluation.check());
        self.assert_runs("(g 1)", "3\n");
    }

    fn assert_runs(&self, forms: &str, printed: &str) {
        let outcome = self.evaluation.outcome(forms);
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), printed);
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
    }
}

#[test]
fn a_misspelled_impl_stops_a_function_of_the_use_that_names_the_type() {
    OutsideImpl::beside(ONE_USE, "eval_outside_imp", MISSPELLED_SHOW).assert_stops_only("(mk)");
}

#[test]
fn a_malformed_impl_stops_a_function_of_the_use_that_names_the_type() {
    OutsideImpl::beside(ONE_USE, "eval_outside_impl", MALFORMED_SHOW).assert_stops_only("(mk)");
}

#[test]
fn a_misspelled_impl_stops_a_function_of_another_use() {
    OutsideImpl::beside(TWO_USES, "eval_outside_imp_two", MISSPELLED_SHOW)
        .assert_stops_only("(mk)");
}

#[test]
fn a_malformed_impl_stops_a_function_of_another_use() {
    OutsideImpl::beside(TWO_USES, "eval_outside_impl_two", MALFORMED_SHOW)
        .assert_stops_only("(mk)");
}

#[test]
fn a_misspelled_impl_stops_a_function_of_another_library() {
    OutsideImpl::beside(ANOTHER_LIBRARY, "eval_outside_imp_other", MISSPELLED_SHOW)
        .assert_stops_only("(mk2)");
}

#[test]
fn a_malformed_impl_stops_a_function_of_another_library() {
    OutsideImpl::beside(ANOTHER_LIBRARY, "eval_outside_impl_other", MALFORMED_SHOW)
        .assert_stops_only("(mk2)");
}

#[test]
fn a_misspelled_impl_stops_a_definition_that_needs_its_trait() {
    let broken = "(imp sized point\n  (area (self) 9))";
    OutsideImpl::beside(SIZED_BY_ITS_LIBRARY, "eval_outside_imp_sized", broken)
        .assert_stops_only("(j)");
}

#[test]
fn a_malformed_impl_stops_a_definition_that_needs_its_trait() {
    let broken = "(impl sized point\n  (area (self) 9 (nosuch)))";
    OutsideImpl::beside(SIZED_BY_ITS_LIBRARY, "eval_outside_impl_sized", broken)
        .assert_stops_only("(j)");
}

#[test]
fn an_impl_of_a_misspelled_trait_and_type_stops_every_imported_name() {
    let broken = "(impl shw pont\n  (write-form (self out) (write-form \"P\" out)))";
    OutsideImpl::beside(TWO_USES, "eval_outside_unknown", broken).assert_stops_only("(mk)");
}

#[test]
fn an_impl_of_a_misspelled_type_stops_the_types_of_the_module() {
    let broken = "(impl show pont\n  (write-form (self out) (write-form \"P\" out)))";
    OutsideImpl::beside("(defstruct point :x int)", "eval_impl_of_no_type", broken)
        .assert_stops_only("(->point 1)");
}

#[test]
fn a_derive_of_a_misspelled_type_stops_the_types_of_the_module() {
    OutsideImpl::beside(
        "(defenum tone dark light)",
        "eval_derive_of_no_type",
        "(derive tonne eq)",
    )
    .assert_stops_only("tone/dark");
}

#[test]
fn an_impl_with_a_stray_type_of_the_module_stops_every_imported_name() {
    let sound = format!("{TWO_USES}\n(defstruct own :y int)");
    let broken = "(impl show point own\n  (write-form (self out) (write-form \"P\" out)))";
    OutsideImpl::beside(&sound, "eval_outside_stray", broken).assert_stops_only("(mk)");
}

#[test]
fn a_derive_of_an_imported_type_stops_every_imported_name() {
    OutsideImpl::beside(TWO_USES, "eval_outside_derive", "(derive point clone)")
        .assert_stops_only("(mk)");
}

#[test]
fn a_text_view_of_an_imported_type_stops_every_imported_name() {
    let broken = "(text-view (ref point) (ref str) 3)";
    OutsideImpl::beside(TWO_USES, "eval_outside_text_view", broken).assert_stops_only("(mk)");
}

#[test]
fn a_text_view_of_a_type_of_the_module_does_not_stop_a_function_of_a_use() {
    let sound = format!("{TWO_USES}\n(defstruct own :y int)");
    let broken = "(text-view (ref own) (ref str) 3)";
    OutsideImpl::beside(&sound, "eval_own_text_view", broken)
        .assert_runs("(mk)", "(->point :x 2)\n");
}

#[test]
fn an_impl_of_a_trait_of_the_module_does_not_stop_a_function_that_gives_the_type() {
    let sound = format!("{TWO_USES}\n{OWN_SIZED}");
    let broken = "(impl sized point\n  (area (self) nosuch))";
    let outside = OutsideImpl::beside(&sound, "eval_own_trait", broken);
    outside.assert_runs("(mk)", "(->point :x 2)\n");
    outside.assert_stops_only("(area (mk))");
}

#[test]
fn an_impl_for_a_type_of_the_module_does_not_stop_a_function_of_another_use() {
    let sound = "(use sized-points sized)\n(use points mk)\n(defstruct own :y int)";
    let broken = "(impl sized own\n  (area (self) nosuch))";
    let outside = OutsideImpl::beside(sound, "eval_own_type", broken);
    outside.assert_runs("(mk)", "(->point :x 2)\n");
    outside.assert_stops_only("(->own 1)");
}

#[test]
fn an_impl_for_a_type_that_holds_a_type_of_the_module_does_not_stop_a_function_of_a_use() {
    let sound = format!("{TWO_USES}\n(use sized-points sized)\n(defstruct own :y int)");
    let broken = "(impl sized (pair int own)\n  (area (self) nosuch))";
    OutsideImpl::beside(&sound, "eval_own_part", broken).assert_runs("(mk)", "(->point :x 2)\n");
}

#[test]
fn a_library_that_loses_an_impl_stops_a_function_of_another_use() {
    OutsideImpl::in_a_library("eval_library_impl", &format!("{SOUND_SHOW}\n{MISTYPED}"))
        .assert_stops_only("(mk)");
}

#[test]
fn a_library_with_a_misspelled_impl_stops_a_function_of_another_use() {
    OutsideImpl::in_a_library("eval_library_imp", MISSPELLED_SHOW).assert_stops_only("(mk)");
}

#[test]
fn a_library_that_implements_its_own_trait_does_not_stop_a_function_of_another_use() {
    let library = format!("{OWN_SIZED}\n(impl sized point\n  (area (self) 9))\n{MISTYPED}");
    OutsideImpl::in_a_library("eval_library_own_trait", &library)
        .assert_runs("(mk)", "(->point :x 2)\n");
}

#[test]
fn a_malformed_signature_stops_no_imported_name_and_no_type_of_the_module() {
    let sound = format!("{ONE_USE}\n(defstruct own :y int)\n(defn f (x) x)");
    let outside = OutsideImpl::beside(&sound, "eval_signature_beside_use", "(type f)");
    outside.assert_runs("(mk)", "(->point :x 2)\n");
    outside.assert_runs("(->own 1)", "(->own :y 1)\n");
}

#[test]
fn a_misspelled_signature_of_prelude_types_stops_no_imported_name_and_no_type_of_the_module() {
    let sound = format!("{ONE_USE}\n(defstruct own :y int)\n(defn f (x) x)");
    let broken = "(tpye f (fn (float) float))";
    let outside = OutsideImpl::beside(&sound, "eval_tpye_beside_use", broken);
    outside.assert_runs("(mk)", "(->point :x 2)\n");
    outside.assert_runs("(->own 1)", "(->own :y 1)\n");
}

#[test]
fn a_misspelled_impl_of_a_trait_and_a_type_of_the_module_stops_no_imported_name() {
    let sound = format!("{ONE_USE}\n{OWN_SIZED}\n(defstruct own :y int)");
    let broken = "(imp sized own\n  (area (self) 9))";
    OutsideImpl::beside(&sound, "eval_own_imp", broken).assert_runs("(mk)", "(->point :x 2)\n");
}

#[test]
fn an_impl_of_a_trait_of_the_module_for_a_misspelled_type_stops_only_the_users_of_the_trait() {
    let sound = format!("{ONE_USE}\n{OWN_SIZED}\n(defstruct own :y int)");
    let broken = "(impl sized pont\n  (area (self) 9))";
    let outside = OutsideImpl::beside(&sound, "eval_own_trait_of_no_type", broken);
    outside.assert_runs("(mk)", "(->point :x 2)\n");
    outside.assert_runs("(->own 1)", "(->own :y 1)\n");
}

#[test]
fn a_malformed_impl_of_an_imported_type_stops_no_type_of_the_module() {
    let sound = format!("{ONE_USE}\n(defstruct own :y int)");
    OutsideImpl::beside(&sound, "eval_impl_beside_own_type", "(impl show point 3)")
        .assert_runs("(->own 1)", "(->own :y 1)\n");
}

#[test]
fn a_derive_of_a_trait_of_the_module_stops_no_imported_type() {
    let sound = format!("{ONE_USE}\n{OWN_SIZED}");
    OutsideImpl::beside(&sound, "eval_derive_of_own_trait", "(derive sized clone)")
        .assert_runs("(mk)", "(->point :x 2)\n");
}
