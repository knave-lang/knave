use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn repl_explains_a_literal_default_through_an_earlier_function_that_passes_its_parameter_on() {
    let sandbox = Sandbox::admitted("repl_literal_default_passed_on");
    let repl = sandbox.compiler_reading(
        "(defn bar (x) (+ 1 2 3 x))\n\
         (defn foo (x) (bar x))\n\
         (defn main () (prn (foo 5)) (prn (bar 55.5)))\n",
        &["repl"],
    );
    assert_snapshot!(repl.stderr());
}

#[test]
fn repl_warns_at_a_macro_from_an_earlier_input_that_hides_a_kernel_type() {
    let sandbox = Sandbox::admitted("repl_kernel_type_macro");
    let repl = sandbox.compiler_reading(
        "(defmacro make-byte () (template (defstruct u8 :n bool)))\n(make-byte)\n",
        &["repl"],
    );
    assert_snapshot!(repl.stderr());
}

#[test]
fn repl_warns_at_a_binder_passed_into_a_macro_from_an_earlier_input() {
    let sandbox = Sandbox::admitted("repl_kernel_type_passed_in");
    let repl = sandbox.compiler_reading(
        "(defmacro define-macro (name body) (template (defmacro (unquote name) () (unquote body))))\n\
         (define-macro make-byte (template (defstruct u8 :n bool)))\n\
         (make-byte)\n",
        &["repl"],
    );
    assert_snapshot!(repl.stderr());
}

#[test]
fn repl_warns_at_a_binder_the_app_passes_to_a_library_generator_in_an_earlier_input() {
    let sandbox = Sandbox::admitted("repl_kernel_type_generator").with_fixture_tree("libraries");
    let repl = sandbox.compiler_reading_in(
        "money-generate-with-app",
        "(use money generate-with)\n(generate-with make-float float)\n(make-float)\n",
        &["repl"],
    );
    assert_snapshot!(repl.stderr());
}
