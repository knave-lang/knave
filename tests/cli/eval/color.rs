use super::SESSION;
use crate::support::sandbox::Sandbox;
use crate::support::value_colors::ValueColors;

#[test]
fn color_follows_the_decision_in_eval_forms_that_do_not_read() {
    let sandbox = Sandbox::admitted("color_eval_forms").with_file("session.knv", SESSION);
    let environment = [("CLICOLOR_FORCE", "1")];
    let eval = sandbox.compiler_with_colors(&environment, &["eval", "session.knv", "("]);
    assert!(eval.stderr().contains("L0101"), "{}", eval.stderr());
    assert!(eval.stderr_is_colored(), "{}", eval.stderr());
}

#[test]
fn color_always_keeps_eval_json_plain() {
    let sandbox = Sandbox::admitted("color_json").with_file("session.knv", SESSION);
    let arguments = [
        "--color",
        "always",
        "eval",
        "--json",
        "session.knv",
        "(+ 1 \"b\")",
    ];
    let eval = sandbox.compiler_with_colors(&[], &arguments);
    let replies = eval.assert_exit_code(1).json_replies();
    let rendered = replies[0]["diagnostics"][0]["rendered"].as_str();
    assert!(
        rendered.is_some_and(|text| text.starts_with("error[L0401]")),
        "{rendered:?}"
    );
}

#[test]
fn color_eval_values_on_a_terminal() {
    let eval = ValueColors::eval_on_a_terminal("color_eval_values", &[], ValueColors::TAG_FORM);
    ValueColors::assert_painted(&eval.assert_exit_code(0).stdout());
}

#[test]
fn color_stays_off_eval_values_when_no_color_is_set() {
    let eval = ValueColors::eval_on_a_terminal(
        "color_eval_values_no_color",
        &[("NO_COLOR", "1")],
        ValueColors::TAG_FORM,
    );
    ValueColors::assert_plain(&eval.assert_exit_code(0).stdout());
}

#[test]
fn color_eval_keeps_a_piped_value_plain_and_colors_the_diagnostics() {
    let forms = format!("(iter (vec 1 2)) {}", ValueColors::TAG_FORM);
    let eval =
        ValueColors::eval_on_a_terminal_then("color_eval_piped_value", &[], &forms, &["|", "cat"]);
    let output = eval.assert_exit_code(0).stdout();
    ValueColors::assert_plain(&output);
    assert!(output.contains("note"), "{output:?}");
    assert!(eval.stdout_is_colored(), "{output:?}");
}
