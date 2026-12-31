use crate::repl::edited_session::EditedSession;
use crate::repl::prompt_colors::PromptColors;
use crate::repl::rendered_screen::RenderedScreen;
use crate::support::keys::Keys;
use crate::support::terminal_screen::TerminalScreen;

#[test]
fn repl_edits_a_line_on_a_terminal() {
    let edited = EditedSession::new("repl_edited_line");
    let typed = format!("(+ 2){} 5\r", Keys::LEFT);
    let session = edited.session(
        &[Keys::AtPrompt(&typed), Keys::AtPrompt(Keys::END_OF_INPUT)],
        &[("NO_COLOR", "1")],
    );
    assert!(session.contains("(+ 2 5)"), "{session:?}");
    assert!(session.contains("\r\n7\r\n"), "{session:?}");
}

#[test]
fn repl_indents_a_typed_line_inside_an_unclosed_list() {
    let edited = EditedSession::new("repl_typed_continuation");
    let session = edited.session(
        &[
            Keys::AtPrompt("(defn twice (x)\r(* 2 x))\r"),
            Keys::AtPrompt("(twice 4)\r"),
            Keys::AtPromptAfter("\r\n8\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1")],
    );
    let screen = RenderedScreen::of(&session);
    assert!(
        screen.contains("> (defn twice (x)\n  (* 2 x))\n"),
        "{screen}"
    );
}

#[test]
fn repl_adds_no_spaces_inside_an_unclosed_string() {
    let edited = EditedSession::new("repl_string_continuation");
    let session = edited.session(
        &[
            Keys::AtPrompt("(println \"a\rb\")\r"),
            Keys::AtPromptAfter("\r\na\r\nb\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1")],
    );
    let screen = RenderedScreen::of(&session);
    assert!(screen.contains("> (println \"a\nb\")\na\nb\n"), "{screen}");
}

#[test]
fn repl_reads_plain_lines_on_an_unsupported_terminal() {
    let edited = EditedSession::new("repl_dumb_terminal");
    let session = edited.session(
        &[
            Keys::AfterOutput("> ", "(+ 1 2)\n"),
            Keys::AfterOutput("\r\n3\r\n> ", "(+ 1\n"),
            Keys::AfterOutput("  ", Keys::END_OF_INPUT),
        ],
        &[("TERM", "dumb")],
    );
    assert!(session.contains("error[L0101]"), "{session:?}");
    assert!(
        !session.contains(TerminalScreen::PROMPT_READY),
        "{session:?}"
    );
}

#[test]
fn repl_shows_a_multi_line_paste_once() {
    let edited = EditedSession::new("repl_paste");
    let paste = format!(
        "{}(defn twice (x)\n  (* 2 x))\n(twice 4)\n{}\r",
        Keys::PASTE_START,
        Keys::PASTE_END
    );
    let session = edited.session(
        &[Keys::AtPrompt(&paste), Keys::AtPrompt(Keys::END_OF_INPUT)],
        &[("NO_COLOR", "1")],
    );
    assert!(
        session.contains("> (defn twice (x)\r\n  (* 2 x))\r\n(twice 4)\r\n"),
        "{session:?}"
    );
    assert!(session.contains("\r\n8\r\n"), "{session:?}");
    assert!(!session.contains("  > "), "{session:?}");
}

#[test]
fn repl_keeps_lines_typed_ahead_of_the_prompt() {
    let edited = EditedSession::new("repl_typed_ahead");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r(+ 3\r 4)\r"),
            Keys::AtPromptAfter("\r\n7\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1")],
    );
    assert!(session.contains("\r\n3\r\n"), "{session:?}");
    assert!(session.contains(" 4)\u{1b}[?2004l\r\n7\r\n"), "{session:?}");
}

#[test]
fn repl_colors_the_input_as_it_is_typed() {
    let edited = EditedSession::new("repl_input_colors");
    let session = edited
        .typing(
            &[
                Keys::AtPrompt(EditedSession::INPUT_LINE),
                Keys::AtPrompt(Keys::END_OF_INPUT),
            ],
            &[],
        )
        .stdout();
    for (color, text) in [
        (anstyle::AnsiColor::Cyan.on_default(), ":x"),
        (anstyle::AnsiColor::Yellow.on_default(), "1"),
        (anstyle::AnsiColor::Green.on_default(), "\"s\""),
        (anstyle::Style::new().dimmed(), "; c"),
    ] {
        let styled = EditedSession::styled(color, text);
        assert!(session.contains(&styled), "{styled:?} in {session:?}");
    }
}

#[test]
fn repl_leaves_the_input_plain_when_color_is_off() {
    let edited = EditedSession::new("repl_input_plain");
    let session = edited
        .typing(
            &[
                Keys::AtPrompt(EditedSession::INPUT_LINE),
                Keys::AtPrompt(Keys::END_OF_INPUT),
            ],
            &[("NO_COLOR", "1")],
        )
        .stdout();
    assert!(session.contains("(f :x 1 \"s\") ; c"), "{session:?}");
    assert!(!PromptColors::is_styled(&session), "{session:?}");
}

#[test]
fn repl_quits_at_an_empty_prompt_on_end_of_input() {
    let edited = EditedSession::new("repl_end_of_input");
    let quit = edited.typing(&[Keys::AtPrompt(Keys::END_OF_INPUT)], &[]);
    assert_eq!(quit.assert_exit_code(0).stderr(), "");
}

#[test]
fn repl_drops_the_typed_input_on_interrupt() {
    let edited = EditedSession::new("repl_interrupt_typing");
    let interrupted = format!("(+ 1{}", Keys::INTERRUPT);
    let session = edited.session(
        &[
            Keys::AtPrompt(&interrupted),
            Keys::AtPrompt("(+ 2 3)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    assert!(
        session.contains(&EditedSession::printed_number("5")),
        "{session:?}"
    );
    assert_eq!(edited.history(), "#V2\n(+ 2 3)\n");
}

#[test]
fn repl_reports_unreadable_input_on_a_terminal() {
    let edited = EditedSession::new("repl_unreadable_terminal");
    let session = edited
        .typing(&[Keys::BytesAtPrompt(b"\xff\r")], &[("NO_COLOR", "1")])
        .assert_exit_code(2)
        .stdout();
    assert!(
        session.contains("error: cannot read standard input: invalid data"),
        "{session:?}"
    );
}
