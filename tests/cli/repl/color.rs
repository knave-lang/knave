use crate::repl::prompt_colors::PromptColors;
use crate::support::keys::Keys;
use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;
use crate::support::value_colors::ValueColors;

#[test]
fn color_repl_prompt_and_exit_note_on_a_terminal() {
    let session = PromptColors::session("color_repl", &[("TERM", "xterm")], &["repl"]);
    assert!(session.contains(&PromptColors::prompt()), "{session:?}");
    assert!(session.contains(&PromptColors::exit_note()), "{session:?}");
}

#[test]
fn color_stays_off_the_repl_prompt_and_exit_note_when_no_color_is_set() {
    let session = PromptColors::session(
        "color_repl_no_color",
        &[("TERM", "xterm"), ("NO_COLOR", "1")],
        &["repl"],
    );
    assert!(!PromptColors::is_styled(&session), "{session:?}");
    assert!(session.contains("> "), "{session:?}");
    assert!(
        session.contains(&PromptColors::plain_exit_note()),
        "{session:?}"
    );
}

#[test]
fn color_never_keeps_the_repl_prompt_and_exit_note_plain() {
    let session = PromptColors::session(
        "color_repl_never",
        &[("TERM", "xterm")],
        &["--color", "never", "repl"],
    );
    assert!(!PromptColors::is_styled(&session), "{session:?}");
    assert!(session.contains("> "), "{session:?}");
    assert!(
        session.contains(&PromptColors::plain_exit_note()),
        "{session:?}"
    );
}

#[test]
fn color_repl_values_by_token_kind() {
    let session = ValueColors::session("color_repl_values", &[], &["repl"]);
    ValueColors::assert_painted(&session);
}

#[test]
fn color_repl_passes_the_program_escape_codes_unchanged() {
    let sandbox = Sandbox::admitted("color_repl_program_codes");
    let session = sandbox
        .compiler_on_a_terminal_reading(
            &[
                Keys::AtPrompt("(println \"\\u{1b}[35mviolet\\u{1b}[0m\")\r"),
                Keys::AtPrompt(Keys::END_OF_INPUT),
            ],
            &[("TERM", "xterm")],
            &["repl"],
        )
        .assert_exit_code(0)
        .stdout();
    assert!(session.contains(ValueColors::PROGRAM_COLORS), "{session:?}");
}

#[test]
fn color_repl_shows_the_program_prompt_before_it_reads() {
    let sandbox = Sandbox::admitted("color_repl_program_prompt");
    let session = sandbox
        .compiler_on_a_terminal_reading(
            &[
                Keys::AtPrompt("(do (println (str \"na\" \"me?\")) (read-line))\r"),
                Keys::AfterOutput("name?", "ana\r"),
                Keys::AtPrompt(Keys::END_OF_INPUT),
            ],
            &[("TERM", "xterm")],
            &["repl"],
        )
        .assert_exit_code(0)
        .stdout();
    let painted = ValueColors::styled(anstyle::AnsiColor::Green.on_default(), "\"ana\"");
    assert!(session.contains(&painted), "{session:?}");
}

#[test]
fn color_stays_off_repl_values_when_no_color_is_set() {
    let session = ValueColors::session(
        "color_repl_values_no_color",
        &[("NO_COLOR", "1")],
        &["repl"],
    );
    ValueColors::assert_plain(&session);
}

#[test]
fn color_never_keeps_repl_values_plain() {
    let session = ValueColors::session(
        "color_repl_values_never",
        &[],
        &["--color", "never", "repl"],
    );
    ValueColors::assert_plain(&session);
}

#[test]
fn color_stays_off_repl_values_in_a_pipe() {
    let input = format!("{}{}\n", ValueColors::TAG, ValueColors::TAG_FORM);
    let repl = Sandbox::admitted("color_repl_values_pipe").compiler_reading(input, &["repl"]);
    let output = repl.assert_exit_code(0).stdout();
    assert!(!output.contains(Outcome::ESCAPE), "{output:?}");
    ValueColors::assert_plain(&output);
}
