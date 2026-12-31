use knave::language::Language;

use crate::support::programs::UNUSED_BINDING;
use crate::support::projects::DOCUMENTED_PROJECT;
use crate::support::sandbox::Sandbox;

pub struct LintsFixture;

impl LintsFixture {
    pub const PICKS: &str =
        "(defn pick (x) (match x (_ 1) (_ 2)))\n\n(defn main () (println (pick 2)))\n";

    pub fn project(name: &str, lint: &str, level: Option<&str>, main: &str) -> Sandbox {
        let project_file = match level {
            Some(level) => format!("(defproject demo (lints ({lint} {level})))\n"),
            None => DOCUMENTED_PROJECT.to_string(),
        };
        Sandbox::admitted(name)
            .with_file(&Language::project_file_name(), &project_file)
            .with_file("src/main.knv", main)
    }

    pub fn lint(level: Option<&str>) -> (Option<i32>, String) {
        Self::lint_of("unused-binding", level, UNUSED_BINDING)
    }

    pub fn lint_denying_warnings(level: Option<&str>) -> (Option<i32>, String) {
        let name = format!("lints_deny_warnings_{}", level.unwrap_or("default"));
        let sandbox = Self::project(&name, "unused-binding", level, UNUSED_BINDING);
        let linted = sandbox.compiler(&["lint", "--deny-warnings"]);
        (linted.output.status.code(), linted.stderr())
    }

    pub fn lint_of_an_unreachable_arm(level: Option<&str>) -> (Option<i32>, String) {
        Self::lint_of("unreachable-arm", level, Self::PICKS)
    }

    fn lint_of(lint: &str, level: Option<&str>, main: &str) -> (Option<i32>, String) {
        let name = format!("lints_lint_{lint}_{}", level.unwrap_or("default"));
        let sandbox = Self::project(&name, lint, level, main);
        let linted = sandbox.compiler(&["lint"]);
        (linted.output.status.code(), linted.stderr())
    }

    pub fn doc_write(level: &str) -> (Option<i32>, String) {
        let sandbox = Sandbox::admitted(&format!("lints_doc_write_{level}"))
            .with_file(
                &Language::project_file_name(),
                &format!("(defproject demo (lints (unmatched-link {level})))\n"),
            )
            .with_file(
                "src/a.knv",
                "(export size)\n\n(defn size () \"x [zzz]\" 1)\n",
            );
        let doc = sandbox.compiler(&["doc", "--write"]);
        (doc.output.status.code(), doc.stderr())
    }
}
