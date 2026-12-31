use crate::eval::set_aside::evaluation::Evaluation;

const UNRELATED: &str = "(defn g (x)\n  (* x 2))\n";
const BROKEN_FUNCTION: &str = "(defn f (x)\n  (+ x \"one\"))\n";
const BROKEN_STRUCT: &str = "(defstruct s :x missing)\n";
const BROKEN_TRAIT: &str =
    "(deftrait t\n  (area (fn ((ref self)) int)\n    (fn (self) (+ 1 \"one\"))))\n";
const BROKEN_MACRO: &str = "(defmacro m (x)\n  (let))\n";

struct NamingForm {
    evaluation: Evaluation,
}

impl NamingForm {
    fn beside(broken: &str, name: &str, form: &str) -> Self {
        Self {
            evaluation: Evaluation::of(name, &format!("{broken}{UNRELATED}{form}\n")),
        }
    }

    fn assert_adds_no_note(&self) {
        let outcome = self.evaluation.outcome("(g 1)");
        let notes = outcome.stderr();
        assert_eq!(outcome.assert_exit_code(0).stdout(), "2\n");
        assert_eq!(notes.matches("`eval` set aside").count(), 1, "{notes}");
    }
}

#[test]
fn eval_sets_aside_the_document_of_a_broken_function() {
    let document = "(use prelude/macros document)\n(document f \"doc\")";
    NamingForm::beside(BROKEN_FUNCTION, "eval_document", document).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_document_of_a_broken_type() {
    let document = "(use prelude/macros document)\n(document s \"doc\")";
    NamingForm::beside(BROKEN_STRUCT, "eval_document_type", document).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_document_that_a_macro_writes_for_a_broken_function() {
    let document = "(use prelude/macros document)\n(defrule noted ((name) (document name \"doc\")))\n(noted f)";
    NamingForm::beside(BROKEN_FUNCTION, "eval_document_by_macro", document).assert_adds_no_note();
}

#[test]
fn eval_reports_the_broken_function_that_an_evaluated_document_names() {
    let module = format!("(use prelude/macros document)\n{BROKEN_FUNCTION}{UNRELATED}");
    let evaluation = Evaluation::of("eval_evaluated_document", &module);
    assert_eq!(
        evaluation.transcript("(document f \"doc\")"),
        evaluation.check()
    );
}

#[test]
fn eval_sets_aside_the_export_of_a_broken_function() {
    NamingForm::beside(BROKEN_FUNCTION, "eval_export", "(export f)").assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_signature_of_a_broken_function() {
    NamingForm::beside(BROKEN_FUNCTION, "eval_signature", "(type f (fn (int) int))")
        .assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_derive_of_a_broken_struct() {
    NamingForm::beside(BROKEN_STRUCT, "eval_derive", "(derive s clone)").assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_impl_for_a_broken_struct() {
    let implementation =
        "(deftrait sized\n  (area (fn ((ref self)) int)))\n(impl sized s\n  (area (self) 1))";
    NamingForm::beside(BROKEN_STRUCT, "eval_impl", implementation).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_mismatch_help_of_a_broken_struct() {
    let help = "(mismatch-help int s \"make it\")";
    NamingForm::beside(BROKEN_STRUCT, "eval_mismatch_help", help).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_rust_trait_that_a_broken_struct_implements() {
    let rust_trait = "(deftrait shown (rust \"std::fmt::Debug\") int s)";
    NamingForm::beside(BROKEN_STRUCT, "eval_rust_trait", rust_trait).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_foreign_names_of_a_broken_function() {
    let foreign =
        "(use prelude/foreign foreign-names)\n(foreign-names f \"add one\" :python (fsum))";
    NamingForm::beside(BROKEN_FUNCTION, "eval_foreign_names", foreign).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_header_shape_of_a_broken_macro() {
    let shape = "(use prelude/macros header-shape)\n(header-shape (m x))";
    NamingForm::beside(BROKEN_MACRO, "eval_header_shape", shape).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_test_of_a_broken_function() {
    let test = "(use prelude/test assert)\n(deftest prints\n  (assert (= (f \"a\") (f \"b\"))))";
    NamingForm::beside(BROKEN_FUNCTION, "eval_test", test).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_impl_of_a_broken_trait() {
    let form = "(defstruct p :x int)\n(impl t p)";
    NamingForm::beside(BROKEN_TRAIT, "eval_impl_of_trait", form).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_a_trait_whose_supertrait_is_broken() {
    let form = "(deftrait (u (t))\n  (go (fn ((ref self)) int)))";
    NamingForm::beside(BROKEN_TRAIT, "eval_supertrait", form).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_a_trait_whose_method_names_a_broken_struct() {
    let form = "(deftrait u\n  (go (fn ((ref self)) s)))";
    NamingForm::beside(BROKEN_STRUCT, "eval_method_type", form).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_a_struct_whose_field_is_a_broken_struct() {
    let form = "(defstruct r :s s)";
    NamingForm::beside(BROKEN_STRUCT, "eval_field_type", form).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_an_enum_whose_case_holds_a_broken_struct() {
    let form = "(defenum r (a s) b)";
    NamingForm::beside(BROKEN_STRUCT, "eval_case_type", form).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_a_value_whose_type_names_a_broken_struct() {
    let form = "(def (z (option s)) none)";
    NamingForm::beside(BROKEN_STRUCT, "eval_value_type", form).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_the_text_view_of_a_broken_struct() {
    let form = "(text-view (ref s) (ref str) \"{0}\")";
    NamingForm::beside(BROKEN_STRUCT, "eval_text_view", form).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_a_macro_whose_template_names_a_broken_function() {
    let form =
        "(use prelude/macros defmacro template)\n(defmacro w (x) (template (f (unquote x))))";
    NamingForm::beside(BROKEN_FUNCTION, "eval_macro_template", form).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_a_rule_whose_template_names_a_broken_function() {
    let form = "(defrule w ((x) (f x)))";
    NamingForm::beside(BROKEN_FUNCTION, "eval_rule_template", form).assert_adds_no_note();
}

#[test]
fn eval_sets_aside_a_signature_whose_bound_is_a_broken_trait() {
    let form = "(type z (where ((a t)) (fn (a) int)))\n(defn z (x) 1)";
    NamingForm::beside(BROKEN_TRAIT, "eval_signature_bound", form).assert_adds_no_note();
}

#[test]
fn eval_runs_a_form_whose_note_names_a_broken_function_without_documenting_it() {
    let form = "(use code add-module-note list)\n(use prelude/macros defmacro)\n(defmacro remark (name)\n  (add-module-note (quote remarks) (list \"about\" name))\n  3)";
    let remark = NamingForm::beside(BROKEN_FUNCTION, "eval_remark", form);
    let outcome = remark.evaluation.outcome("(remark f)");
    assert_eq!(outcome.assert_exit_code(0).stdout(), "3\n");
}
