use knave::language::Language;

use crate::support::sandbox::Sandbox;

struct NeedlessDeriveProject;

impl NeedlessDeriveProject {
    const BADGES: &str = "(export ->badge badge badge-level)\n\n(defstruct badge\n  :name string\n  :level int)\n\n(derive badge clone partial-eq)\n\n(defn badge-level (badge) (:level badge))\n";
    const MAIN: &str = "(use badges ->badge badge-level)\n\n(defn main ()\n  (println (badge-level (->badge :name (str \"ana\") :level 2))))\n";

    fn at_level(name: &str, level: &str) -> Sandbox {
        let project_file = format!("(defproject demo (lints (needless-derive {level})))\n");
        Self::with_project_file(name, &project_file)
    }

    fn with_project_file(name: &str, project_file: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_file(&Language::project_file_name(), project_file)
            .with_file("src/badges.knv", Self::BADGES)
            .with_file("src/main.knv", Self::MAIN)
    }
}

#[test]
fn lint_prints_a_warned_needless_derive_and_exits_zero() {
    let sandbox = NeedlessDeriveProject::at_level("lint_needless_derive_warn", "warn");
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(0).stderr();
    assert!(stderr.starts_with("warning[L0811]: "), "{stderr}");
}

#[test]
fn lint_leaves_needless_derive_off_unless_the_project_turns_it_on() {
    let sandbox =
        NeedlessDeriveProject::with_project_file("lint_needless_derive_off", "(defproject demo)\n");
    let lint = sandbox.compiler(&["lint"]);
    lint.assert_exit_code(0);
    assert_eq!(lint.stderr(), "");
}

#[test]
fn lint_keeps_a_derive_form_on_a_type_that_a_test_changes_in_place() {
    let sandbox = NeedlessDeriveProject::at_level("lint_needless_derive_test_changes", "warn")
        .with_file(
            "tests/badges-test.knv",
            "(use badges ->badge badge-level)\n\n(defn promote! (badge)\n  (set! (:level badge) 3))\n\n(deftest promotes\n  (let (pin (->badge :name (str \"ana\") :level 2))\n    (promote! pin)\n    (assert (= (badge-level pin) 3))))\n",
        );
    let lint = sandbox.compiler(&["lint"]);
    lint.assert_exit_code(0);
    assert!(!lint.stderr().contains("L0811"), "{}", lint.stderr());
}
