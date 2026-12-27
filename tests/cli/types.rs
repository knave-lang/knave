use crate::support::programs::GREETING;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const LITERAL_FOR_REBUILT_TEXT: &str = "(defn shout (text times)\n  (if (= times 0)\n    (println text)\n    (shout (str text \"!\") (- times 1))))\n\n(defn main ()\n  (shout \"hi\" 3))\n";
const STRUCTS: &str = "(defstruct person :name string :age i64)\n(defstruct ticket :id u32)\n(derive ticket debug)\n\n(defn main () (do))\n";

#[test]
fn types_prints_each_function() {
    let sandbox = Sandbox::admitted("types").with_file("greeting.knv", GREETING);
    let types = sandbox.compiler(&["types", "greeting.knv"]);
    assert_snapshot!(types.assert_exit_code(0).stdout());
}

#[test]
fn types_prints_inferred_struct_derives() {
    let sandbox = Sandbox::admitted("types_structs").with_file("structs.knv", STRUCTS);
    let types = sandbox.compiler(&["types", "structs.knv"]);
    assert_snapshot!(types.assert_exit_code(0).stdout());
}

#[test]
fn types_prints_a_type_error_once_with_its_note() {
    let sandbox =
        Sandbox::admitted("types_error_once").with_file("shout.knv", LITERAL_FOR_REBUILT_TEXT);
    let types = sandbox.compiler(&["types", "shout.knv"]);
    assert_snapshot!(types.assert_exit_code(1).stderr());
}

#[test]
fn types_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("types_closed_pipe").with_file("greeting.knv", GREETING);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["types", "greeting.knv"])
        .assert_silent_success();
}

#[test]
fn types_prints_a_written_f64_as_float() {
    let sandbox = Sandbox::admitted("types_float_name").with_file(
        "rates.knv",
        "(type adjust (fn (f64) float))\n(defn adjust (value) value)\n(defn main () (do))\n",
    );
    let types = sandbox.compiler(&["types", "rates.knv"]);
    assert_eq!(
        types.assert_exit_code(0).stdout(),
        "(type adjust (fn (float) float))\n(type main (fn () unit))\n"
    );
}
