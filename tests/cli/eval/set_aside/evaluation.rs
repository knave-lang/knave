use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;

const BROKEN_LIBRARY: &str =
    "(export thing side)\n(def side 3)\n(defn thing (x)\n  (+ x \"one\"))\n";
const MODULE: &str = "session.knv";

pub struct Evaluation {
    sandbox: Sandbox,
}

impl Evaluation {
    pub fn of(name: &str, module: &str) -> Self {
        Self {
            sandbox: Sandbox::admitted(name).with_file(MODULE, module),
        }
    }

    pub fn with_file(self, file: &str, text: &str) -> Self {
        Self {
            sandbox: self.sandbox.with_file(file, text),
        }
    }

    pub fn beside_library(name: &str, module: &str) -> Self {
        Self::of(name, module).with_file("library.knv", BROKEN_LIBRARY)
    }

    pub fn transcript(&self, forms: &str) -> String {
        self.outcome(forms).transcript()
    }

    pub fn outcome(&self, forms: &str) -> Outcome {
        self.sandbox.compiler(&["eval", MODULE, forms])
    }

    pub fn transcript_at(&self, line: &str, column: &str, forms: &str) -> String {
        self.sandbox
            .compiler(&["eval", "--line", line, "--column", column, MODULE, forms])
            .transcript()
    }

    pub fn json(&self, forms: &str) -> String {
        self.sandbox
            .compiler(&["eval", "--json", MODULE, forms])
            .transcript()
    }

    pub fn check(&self) -> String {
        self.sandbox.compiler(&["check", MODULE]).transcript()
    }
}
