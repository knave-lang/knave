use knave::diagnostic::DiagnosticRenderer;
use knave::source::SourceMap;

use crate::support::keys::Keys;
use crate::support::sandbox::Sandbox;

const PROMPT_EXIT_ON_A_TERMINAL: &[Keys] = &[
    Keys::AtPrompt("(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\r"),
    Keys::AtPrompt("(exit 3)\r"),
    Keys::AtPrompt(Keys::END_OF_INPUT),
];

pub struct PromptColors;

impl PromptColors {
    const EXIT_NOTE: &str = "the program exited with code 3";
    const CONTROL_SEQUENCE: &str = "\u{1b}[";

    pub fn prompt() -> String {
        let style = DiagnosticRenderer::GUTTER_STYLE;
        format!("{style}> {style:#}")
    }

    pub fn exit_note() -> String {
        DiagnosticRenderer::styled(&SourceMap::default()).render_note(Self::EXIT_NOTE)
    }

    pub fn plain_exit_note() -> String {
        format!("note: {}", Self::EXIT_NOTE)
    }

    pub fn is_styled(session: &str) -> bool {
        session
            .split(Self::CONTROL_SEQUENCE)
            .skip(1)
            .any(|sequence| {
                sequence
                    .trim_start_matches(|character: char| {
                        character.is_ascii_digit() || character == ';'
                    })
                    .starts_with('m')
            })
    }

    pub fn session(name: &str, environment: &[(&str, &str)], arguments: &[&str]) -> String {
        let sandbox = Sandbox::admitted(name);
        sandbox
            .compiler_on_a_terminal_reading(PROMPT_EXIT_ON_A_TERMINAL, environment, arguments)
            .assert_exit_code(0)
            .stdout()
    }
}
