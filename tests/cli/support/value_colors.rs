use crate::support::keys::Keys;
use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;

pub struct ValueColors;

impl ValueColors {
    pub const TAG: &str = "(defstruct tag :name string :size i64)\n";
    pub const TAG_FORM: &str = "(->tag :name (str \"an\" \"a\") :size (+ 1 1))";
    const TAG_VALUE: &str = "(->tag :name \"ana\" :size 2)";
    pub const PROGRAM_COLORS: &str = "\u{1b}[35mviolet\u{1b}[0m";

    fn painted_value() -> String {
        let keyword = anstyle::AnsiColor::Cyan.on_default();
        format!(
            "(->tag {} {} {} {})",
            Self::styled(keyword, ":name"),
            Self::styled(anstyle::AnsiColor::Green.on_default(), "\"ana\""),
            Self::styled(keyword, ":size"),
            Self::styled(anstyle::AnsiColor::Yellow.on_default(), "2"),
        )
    }

    pub fn styled(style: anstyle::Style, text: &str) -> String {
        format!("{style}{text}{style:#}")
    }

    pub fn assert_painted(output: &str) {
        let painted = Self::painted_value();
        assert!(output.contains(&painted), "{painted:?} in {output:?}");
    }

    pub fn assert_plain(output: &str) {
        assert!(output.contains(Self::TAG_VALUE), "{output:?}");
    }

    fn typed_value() -> String {
        format!("{}\r", Self::TAG_FORM)
    }

    pub fn session(name: &str, environment: &[(&str, &str)], arguments: &[&str]) -> String {
        let environment: Vec<(&str, &str)> = [("TERM", "xterm")]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        let typed_tag = Self::TAG.replace('\n', "\r");
        let typed_value = Self::typed_value();
        Sandbox::admitted(name)
            .compiler_on_a_terminal_reading(
                &[
                    Keys::AtPrompt(&typed_tag),
                    Keys::AtPrompt(&typed_value),
                    Keys::AtPrompt(Keys::END_OF_INPUT),
                ],
                &environment,
                arguments,
            )
            .assert_exit_code(0)
            .stdout()
    }

    pub fn eval_on_a_terminal(name: &str, environment: &[(&str, &str)], forms: &str) -> Outcome {
        Self::eval_on_a_terminal_then(name, environment, forms, &[])
    }

    pub fn eval_on_a_terminal_then(
        name: &str,
        environment: &[(&str, &str)],
        forms: &str,
        shell_words: &[&str],
    ) -> Outcome {
        let environment: Vec<(&str, &str)> = [("TERM", "xterm")]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        let quoted = format!("'{forms}'");
        let arguments: Vec<&str> = ["eval", "tags.knv", &quoted]
            .into_iter()
            .chain(shell_words.iter().copied())
            .collect();
        Sandbox::admitted(name)
            .with_file("tags.knv", Self::TAG)
            .compiler_on_a_terminal(&environment, &arguments)
    }
}
