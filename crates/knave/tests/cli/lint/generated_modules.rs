use std::ops::RangeInclusive;

use knave::language::Language;

use crate::support::programs::UNUSED_BINDING;
use crate::support::sandbox::Sandbox;

struct ManyFiles;

impl ManyFiles {
    const COUNT_PAST_THE_LINE_LIMIT: usize = 151;

    fn project(name: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_file(&Language::project_file_name(), "(defproject crowded)\n")
            .with_file("src/main.knv", "(defn main () (println 1))\n")
    }

    fn tests(name: &str) -> Sandbox {
        Self::numbers().fold(Self::project(name), |sandbox, number| {
            sandbox.with_file(
                &format!("tests/case-{number}.knv"),
                &Self::test_definition(number),
            )
        })
    }

    fn tasks(name: &str) -> Sandbox {
        Self::numbers().fold(Self::project(name), |sandbox, number| {
            sandbox.with_file(
                &format!("tasks/chore-{number}.knv"),
                &format!("(deftask chore-{number} () (println {number}))\n"),
            )
        })
    }

    fn long_test_file() -> String {
        Self::numbers().map(Self::test_definition).collect()
    }

    fn test_definition(number: usize) -> String {
        format!("(deftest holds-{number} (assert (= {number} {number})))\n")
    }

    fn numbers() -> RangeInclusive<usize> {
        1..=Self::COUNT_PAST_THE_LINE_LIMIT
    }
}

#[test]
fn lint_reports_nothing_on_the_runner_of_many_test_files() {
    ManyFiles::tests("lint_many_test_files")
        .compiler(&["lint"])
        .assert_silent_success();
}

#[test]
fn lint_reports_nothing_on_the_runner_of_many_task_files() {
    ManyFiles::tasks("lint_many_task_files")
        .compiler(&["lint"])
        .assert_silent_success();
}

#[test]
fn lint_reports_a_long_test_file() {
    let sandbox = ManyFiles::project("lint_long_test_file")
        .with_file("tests/long-test.knv", &ManyFiles::long_test_file());
    let lint = sandbox.compiler(&["lint"]).stderr();
    assert_eq!(lint.matches("[L0815]").count(), 1, "{lint}");
    assert!(lint.contains("--> tests/long-test.knv:1:1"), "{lint}");
}

#[test]
fn lint_reports_a_file_whose_name_looks_generated() {
    let sandbox =
        Sandbox::admitted("lint_generated_looking_name").with_file("<unused>", UNUSED_BINDING);
    let lint = sandbox.compiler(&["lint", "<unused>"]).stderr();
    assert!(lint.contains("[L0801]"), "{lint}");
    assert!(lint.contains("--> <unused>:2:9"), "{lint}");
}
