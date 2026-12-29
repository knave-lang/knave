use knave::language::Language;

use crate::support::sandbox::Sandbox;

pub struct NeedlessTypeProject;

impl NeedlessTypeProject {
    const TWICE: &str = "(type twice (fn (int) int))\n\n(defn twice (x) (* 2 x))\n\n(defn main () (println (twice 4)))\n";

    pub fn at_level(name: &str, level: &str) -> Sandbox {
        let project_file = format!("(defproject demo (lints (needless-type {level})))\n");
        Self::with_project_file(name, &project_file)
    }

    pub fn with_project_file(name: &str, project_file: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_file(&Language::project_file_name(), project_file)
            .with_file("src/main.knv", Self::TWICE)
    }

    pub fn refused_by_the_entry(name: &str) -> Sandbox {
        let levels = "(needless-type warn) (exported-for-tests allow)";
        Self::with_project_file(name, &format!("(defproject demo (lints {levels}))\n"))
            .with_file(
                "src/scaling.knv",
                "(export scale)\n\n(type scale (fn (u16) u16))\n\n(defn scale (n) (* n 3))\n",
            )
            .with_file(
                "src/tripling.knv",
                "(use scaling scale)\n\n(export triple)\n\n(type triple (fn (u16) u16))\n\n(defn triple (n) (scale n))\n",
            )
            .with_file(
                "src/main.knv",
                "(use scaling scale)\n\n(defn main () (println (scale 2)))\n",
            )
            .with_file(
                "tests/tripling-test.knv",
                "(use tripling triple)\n\n(deftest triples\n  (assert (> (triple 2) 5)))\n",
            )
    }
}
