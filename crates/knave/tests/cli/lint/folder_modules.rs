use knave::language::Language;

use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const CODE: &str = "warning[L0817]";

struct CrowdedProject {
    sandbox: Sandbox,
}

impl CrowdedProject {
    fn new(name: &str, lints: &str) -> Self {
        let project = format!("(defproject crowded {lints})\n");
        Self {
            sandbox: Sandbox::admitted(name)
                .with_file(&Language::project_file_name(), &project)
                .with_file("src/main.knv", "(defn main () (println 1))\n"),
        }
    }

    fn with_modules(self, folder: &str, count: usize) -> Self {
        let sandbox = (0..count).fold(self.sandbox, |sandbox, index| {
            sandbox.with_file(
                &format!("{folder}part-{index}.knv"),
                "(export part)\n\n(def part 1)\n",
            )
        });
        Self { sandbox }
    }

    fn with_file(self, path: &str, text: &str) -> Self {
        Self {
            sandbox: self.sandbox.with_file(path, text),
        }
    }

    fn folder_warnings(&self, arguments: &[&str]) -> Vec<String> {
        let lint = self.sandbox.compiler(arguments);
        let stderr = String::from_utf8_lossy(&lint.output.stderr).into_owned();
        stderr
            .lines()
            .filter(|line| line.starts_with(CODE))
            .map(|line| {
                line.trim_start_matches(CODE)
                    .trim_start_matches(": ")
                    .to_string()
            })
            .collect()
    }

    fn lint(&self) -> Vec<String> {
        self.folder_warnings(&["lint"])
    }
}

#[test]
fn lint_warns_of_a_folder_with_sixteen_modules() {
    let project = CrowdedProject::new("lint_folder_sixteen", "(lints (folder-modules warn))")
        .with_modules("src/", 15);
    let lint = project.sandbox.compiler(&["lint"]);
    assert_snapshot!(lint.assert_exit_code(0).stderr());
}

#[test]
fn lint_accepts_a_folder_with_fifteen_modules() {
    let project = CrowdedProject::new("lint_folder_fifteen", "(lints (folder-modules warn))")
        .with_modules("src/", 14);
    assert!(project.lint().is_empty());
}

#[test]
fn lint_reads_the_threshold_of_the_project() {
    let project = CrowdedProject::new("lint_folder_threshold", "(lints (folder-modules warn 20))")
        .with_modules("src/", 15);
    assert!(project.lint().is_empty());
}

#[test]
fn lint_counts_no_folder_of_a_project_that_does_not_turn_the_rule_on() {
    let project = CrowdedProject::new("lint_folder_off", "").with_modules("src/", 15);
    assert!(project.lint().is_empty());
}

#[test]
fn lint_counts_the_test_the_task_and_the_top_folder() {
    let project = CrowdedProject::new("lint_folder_trees", "(lints (folder-modules warn))")
        .with_modules("tests/", 16)
        .with_modules("tasks/", 16)
        .with_modules("", 16);
    assert_eq!(
        project.lint(),
        [
            "folder `./` holds 16 modules",
            "folder `tasks/` holds 16 modules",
            "folder `tests/` holds 16 modules",
        ]
    );
}

#[test]
fn lint_counts_no_folder_of_a_project_nested_in_a_tree() {
    let project = CrowdedProject::new("lint_folder_nested", "(lints (folder-modules warn 1))")
        .with_file("tests/app/project.knv", "(defproject app)\n")
        .with_file("tasks/app/project.knv", "(defproject app)\n")
        .with_modules("tests/app/src/", 2)
        .with_modules("tasks/app/", 2)
        .with_modules("tests/", 2);
    assert_eq!(project.lint(), ["folder `tests/` holds 2 modules"]);
}

#[test]
fn lint_of_a_path_prints_the_folders_under_it() {
    let project = CrowdedProject::new("lint_folder_paths", "(lints (folder-modules warn 1))")
        .with_modules("src/", 1)
        .with_modules("src/menu/", 2);
    let both = [
        "folder `src/` holds 2 modules",
        "folder `src/menu/` holds 2 modules",
    ];
    assert_eq!(project.folder_warnings(&["lint", "src"]), both);
    assert_eq!(project.folder_warnings(&["lint", "src/menu"]), both[1..]);
    assert!(
        project
            .folder_warnings(&["lint", "src/main.knv"])
            .is_empty()
    );
}

#[test]
fn lint_counts_the_folders_beside_a_program_that_fails() {
    let project = CrowdedProject::new("lint_folder_failing", "(lints (folder-modules warn 1))")
        .with_modules("src/", 1)
        .with_file("src/broken.knv", "(def broken missing)\n");
    assert_eq!(project.lint(), ["folder `src/` holds 3 modules"]);
}

#[test]
fn lint_denies_a_crowded_folder() {
    let project = CrowdedProject::new("lint_folder_deny", "(lints (folder-modules deny 1))")
        .with_modules("src/", 1);
    let lint = project.sandbox.compiler(&["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(
        stderr.contains("error[L0817]: folder `src/` holds 2 modules"),
        "{stderr}"
    );
    assert!(
        stderr.contains("when a folder holds more than 1 module\n"),
        "{stderr}"
    );
}

#[test]
fn check_reports_a_threshold_of_a_rule_that_is_off() {
    let project = CrowdedProject::new("check_idle_threshold", "(lints (folder-modules 20))");
    let check = project.sandbox.compiler(&["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0738]"), "{stderr}");
}
