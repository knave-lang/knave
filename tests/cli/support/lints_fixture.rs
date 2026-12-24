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
        let name = format!("lints_lint_{}", level.unwrap_or("default"));
        let sandbox = Self::project(&name, "unused-binding", level, UNUSED_BINDING);
        let lint = sandbox.compiler(&["lint"]);
        (lint.output.status.code(), lint.stderr())
    }

    pub fn check(level: Option<&str>) -> (Option<i32>, String) {
        let name = format!("lints_check_{}", level.unwrap_or("default"));
        let sandbox = Self::project(&name, "unreachable-arm", level, Self::PICKS);
        let check = sandbox.compiler(&["check"]);
        (check.output.status.code(), check.stderr())
    }

    const PICK_THEN_CALL: &str = "(defn pick (x) (match x (_ 41) (_ 2)))\n(pick 7)\n";

    pub const REPLACE_A_CALLED_FUNCTION: &str = "(defn f () 1)\n(defn g () (+ (f) 1))\n(defn f () (match 3 (_ \"s\") (_ \"t\")))\n(g)\n(f)\n";

    pub fn repl(level: Option<&str>) -> (String, String) {
        let name = format!("lints_repl_{}", level.unwrap_or("default"));
        Self::repl_reading(&name, level, Self::PICK_THEN_CALL)
    }

    pub fn repl_reading(name: &str, level: Option<&str>, input: &str) -> (String, String) {
        let main = "(defn main () (println 0))\n";
        let sandbox = Self::project(name, "unreachable-arm", level, main);
        let repl = sandbox.compiler_reading(input, &["repl"]);
        (repl.stdout(), repl.stderr())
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
