use knave::language::Language;

use crate::support::keys::Keys;
use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;

pub struct EditedSession {
    pub sandbox: Sandbox,
}

impl EditedSession {
    pub const INPUT_LINE: &str = "(f :x 1 \"s\") ; c\r";

    pub fn new(name: &str) -> Self {
        Self {
            sandbox: Sandbox::admitted(name),
        }
    }

    pub fn typing(&self, typed: &[Keys], environment: &[(&str, &str)]) -> Outcome {
        let environment: Vec<(&str, &str)> = [("TERM", "xterm")]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        self.sandbox
            .compiler_on_a_terminal_reading(typed, &environment, &["repl"])
    }

    pub fn session(&self, typed: &[Keys], environment: &[(&str, &str)]) -> String {
        self.typing(typed, environment).assert_exit_code(0).stdout()
    }

    pub fn with_tool(self, name: &str, script: &str) -> Self {
        Self {
            sandbox: self
                .sandbox
                .with_executable(&format!("tools/{name}"), script),
        }
    }

    pub fn path_with_tools(&self) -> String {
        format!(
            "{}:{}",
            self.sandbox.directory.join("tools").display(),
            std::env::var("PATH").expect("the tests run with a PATH")
        )
    }

    pub fn history(&self) -> String {
        self.sandbox
            .written_file(&Self::history_path(Sandbox::STATE_DIRECTORY))
    }

    pub fn history_path(state: &str) -> String {
        format!("{state}/{}/history", Language::NAME)
    }

    pub fn styled(style: anstyle::Style, text: &str) -> String {
        format!("{style}{text}{style:#}")
    }

    pub fn printed_number(number: &str) -> String {
        let painted = Self::styled(anstyle::AnsiColor::Yellow.on_default(), number);
        format!("\r\n{painted}\r\n")
    }

    pub fn history_notes(session: &str) -> usize {
        session.matches("history is off").count()
    }
}
