use knave::language::Language;

use crate::support::sandbox::Sandbox;

pub struct PlacedTestsFixture;

impl PlacedTestsFixture {
    pub fn link(sandbox: &Sandbox, link: &str, target: &str) {
        std::os::unix::fs::symlink(target, sandbox.directory.join(link))
            .expect("the sandbox accepts symbolic links");
    }

    pub fn with_valid_entries(name: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_fixture_tree("placed-tests")
            .without_directory("stock/shared")
            .without_directory("stock/shelf")
    }

    pub fn at_level(name: &str, level: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_fixture_tree("placed-tests")
            .with_file(
                &format!("stock/{}", Language::project_file_name()),
                &format!("(defproject stock\n  (libraries (shelving :path \"src/vendor/shelving\"))\n  (lints (test-outside-tests {level})))\n"),
            )
    }
}
