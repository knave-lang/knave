use crate::eval::set_aside::evaluation::Evaluation;

const FUNCTION: &str = "(defn f (x) x)";
const TRAIT: &str =
    "(deftrait t\n  (go (fn ((ref self)) int)))\n(impl t int\n  (go (s) 1))\n(defn k ()\n  (go 3))";
const STRUCT: &str = "(defstruct point :x int)\n(defn k ()\n  (:x (->point :x 4)))";
const DOCUMENTED: &str = "(use prelude/macros document)\n(def f (fn (x) x))";
const DEFAULTED: &str =
    "(deftrait sized\n  (area (fn ((ref self)) int) 7))\n(defn k ()\n  (area 5))";
const SIZED_INT: &str = "(impl sized int)";
const UNRELATED: &str = "(defn g (x)\n  (* x 2))\n";

struct AttachedForm {
    evaluation: Evaluation,
}

impl AttachedForm {
    fn after(subject: &str, name: &str, attached: &str) -> Self {
        let module = format!("{subject}\n{attached}\n{UNRELATED}");
        Self {
            evaluation: Evaluation::of(name, &module),
        }
    }

    fn assert_stops_only(&self, call: &str) {
        assert_eq!(self.evaluation.transcript(call), self.evaluation.check());
        self.assert_is_one_note();
    }

    fn assert_is_one_note(&self) {
        let outcome = self.evaluation.outcome("(g 1)");
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), "2\n");
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
    }
}

#[test]
fn a_signature_without_a_type_stops_its_function() {
    AttachedForm::after(FUNCTION, "eval_short_type", "(type f)").assert_stops_only("(f 1)");
}

#[test]
fn a_signature_with_a_part_too_many_stops_its_function() {
    AttachedForm::after(FUNCTION, "eval_long_type", "(type f 3 4)").assert_stops_only("(f 1)");
}

#[test]
fn a_signature_that_writes_its_type_first_stops_its_function() {
    AttachedForm::after(FUNCTION, "eval_swapped_type", "(type (fn (int) int) f)")
        .assert_stops_only("(f 1)");
}

#[test]
fn a_signature_that_names_its_function_in_a_list_stops_it() {
    AttachedForm::after(FUNCTION, "eval_listed_type", "(type (f) int)").assert_stops_only("(f 1)");
}

#[test]
fn an_impl_for_a_missing_type_stops_its_trait() {
    AttachedForm::after(TRAIT, "eval_impl_missing", "(impl t missing\n  (go (s) 1))")
        .assert_stops_only("(k)");
}

#[test]
fn an_impl_without_a_type_stops_its_trait() {
    AttachedForm::after(TRAIT, "eval_impl_short", "(impl t)").assert_stops_only("(k)");
}

#[test]
fn an_impl_of_a_missing_trait_stops_its_type() {
    AttachedForm::after(
        STRUCT,
        "eval_impl_nosuch",
        "(impl nosuch point\n  (go (s) 1))",
    )
    .assert_stops_only("(k)");
}

#[test]
fn an_impl_with_a_stray_part_stops_its_type() {
    AttachedForm::after(STRUCT, "eval_impl_stray", "(impl 3 nosuch (vec point))")
        .assert_stops_only("(k)");
}

#[test]
fn an_impl_does_not_stop_a_type_whose_name_a_method_parameter_takes() {
    let own = "(deftrait size\n  (size (fn ((ref self)) int)))\n(defstruct dot :y int)";
    let subject = format!("{own}\n{STRUCT}");
    let implementation = "(impl size dot\n  (size (point) (+ 1 \"one\")))";
    let attached = AttachedForm::after(&subject, "eval_impl_method", implementation);
    let outcome = attached.evaluation.outcome("(k)");
    assert_eq!(outcome.assert_exit_code(0).stdout(), "4\n");
}

#[test]
fn an_impl_without_a_known_subject_is_a_note() {
    AttachedForm::after("", "eval_impl_unknown", "(impl sized)").assert_is_one_note();
}

#[test]
fn a_derive_of_a_missing_type_stops_the_type_it_also_names() {
    AttachedForm::after(STRUCT, "eval_derive_missing", "(derive nosuch point)")
        .assert_stops_only("(k)");
}

#[test]
fn a_text_view_without_a_template_stops_its_type() {
    let subject = "(defstruct s :t string)\n(defn n (x)\n  (len (the (ref str) x)))";
    AttachedForm::after(
        subject,
        "eval_text_view_number",
        "(text-view (ref s) (ref str) 3)",
    )
    .assert_stops_only("(n (ref (->s \"abc\")))");
}

#[test]
fn a_document_without_a_text_stops_its_term() {
    AttachedForm::after(DOCUMENTED, "eval_document_short", "(document f)")
        .assert_stops_only("(f 1)");
}

#[test]
fn a_document_whose_text_is_a_number_stops_its_term() {
    AttachedForm::after(DOCUMENTED, "eval_document_number", "(document f 3)")
        .assert_stops_only("(f 1)");
}

#[test]
fn a_document_that_writes_its_text_first_stops_its_term() {
    AttachedForm::after(
        DOCUMENTED,
        "eval_document_swapped",
        "(document \"text\" (f x))",
    )
    .assert_stops_only("(f 1)");
}

#[test]
fn an_impl_of_a_missing_trait_stops_the_trait_whose_method_it_writes() {
    let subject = "(deftrait t\n  (go (fn ((ref self)) int)))\n(defn k ()\n  (go 3))";
    AttachedForm::after(
        subject,
        "eval_impl_method_only",
        "(impl nosuch int\n  (go (s) 1))",
    )
    .assert_stops_only("(k)");
}

#[test]
fn an_impl_of_a_missing_trait_does_not_stop_a_function_it_writes_as_a_method() {
    let attached = "(impl nosuch int\n  (f (s) 1))";
    let attached = AttachedForm::after(FUNCTION, "eval_impl_function", attached);
    let outcome = attached.evaluation.outcome("(f 1)");
    assert_eq!(outcome.assert_exit_code(0).stdout(), "1\n");
}

#[test]
fn an_impl_of_a_missing_trait_that_writes_no_method_stops_every_trait_of_the_module() {
    AttachedForm::after(DEFAULTED, "eval_impl_no_method", "(impl sizd int)")
        .assert_stops_only("(k)");
}

#[test]
fn an_impl_of_a_missing_trait_that_writes_a_missing_method_stops_every_trait_of_the_module() {
    AttachedForm::after(
        DEFAULTED,
        "eval_impl_missing_method",
        "(impl sizd int\n  (aera (self) 9))",
    )
    .assert_stops_only("(k)");
}

#[test]
fn an_impl_of_a_missing_trait_that_writes_a_method_stops_no_other_trait() {
    let subject = format!("(deftrait t\n  (go (fn ((ref self)) int)))\n{DEFAULTED}\n{SIZED_INT}");
    let attached = "(impl nosuch int\n  (go (s) 1))";
    let attached = AttachedForm::after(&subject, "eval_impl_one_method", attached);
    let outcome = attached.evaluation.outcome("(k)");
    assert_eq!(outcome.assert_exit_code(0).stdout(), "7\n");
}

#[test]
fn an_impl_of_a_known_trait_that_writes_no_method_stops_no_other_trait() {
    let subject = format!("(deftrait t\n  (go (fn ((ref self)) int)))\n{DEFAULTED}\n{SIZED_INT}");
    let attached = AttachedForm::after(&subject, "eval_impl_known_trait", "(impl t int)");
    let outcome = attached.evaluation.outcome("(k)");
    assert_eq!(outcome.assert_exit_code(0).stdout(), "7\n");
}
