use crate::support::sandbox::Sandbox;

const LENDING_PROJECT: &str = "(defproject lint :knave \"99.0.0\" (exported-tasks check where) (lints (unused-binding deny)))\n";
pub const LENT_TASKS: &str = "(deftask check (:path string \".\")
  \"Checks the files under a path.\"
  (let (unused 1) (println (str \"checking \" path))))

(deftask where () (println (working-directory)))

(deftask release () (println \"releasing\"))

(deftask noisy () (match 1 (_ (println \"first\")) (_ (println \"second\"))))

(def working-directory
  (rust \"std::env::current_dir().unwrap().display().to_string()\"
    (fn () string)))
";
pub const OTHER_LENDER: &str = "(defproject other (exported-tasks check))\n";
pub const OTHER_LENT_TASK: &str = "(deftask check () (println \"other check\"))\n";

pub struct LendingLibraries;

impl LendingLibraries {
    pub fn of(test_name: &str, app: &str) -> Sandbox {
        Sandbox::admitted(test_name)
            .with_file("lint/project.knv", LENDING_PROJECT)
            .with_file("lint/tasks/check.knv", LENT_TASKS)
            .with_file("other/project.knv", OTHER_LENDER)
            .with_file("other/tasks/check.knv", OTHER_LENT_TASK)
            .with_file("app/project.knv", app)
    }

    pub fn lint_only(test_name: &str) -> Sandbox {
        Self::of(
            test_name,
            "(defproject app (libraries (lint :path \"../lint\")))\n",
        )
    }

    pub fn both(test_name: &str) -> Sandbox {
        Self::of(
            test_name,
            "(defproject app (libraries (lint :path \"../lint\") (other :path \"../other\")))\n",
        )
    }
}
