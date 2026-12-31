use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use knave_agree::ParallelMap;

use crate::failure::TaskFailure;

pub struct EmittedLints<'a> {
    root: &'a Path,
    snapshot_suffix: String,
}

pub struct LintedProgram {
    pub fixture: String,
    pub warnings: String,
}

impl<'a> EmittedLints<'a> {
    const SNAPSHOTS: &'static str = "crates/knave/tests/snapshots";
    const EMIT_PREFIX: &'static str = "stages__emit_fixtures@";
    const CLI_PREFIX: &'static str = "cli__";
    const MODULE_SEPARATOR: &'static str = "__";
    const EMITTED_TEST_START: &'static str = "emitted_";
    const SNAPSHOT_SUFFIX: &'static str = ".snap";
    const FENCE: &'static str = "---\n";
    const HEADER_FENCES: usize = 2;
    const DIAGNOSTIC_START: &'static str = "error[";
    const WORK_DIRECTORY: &'static str = "target/emitted-lints";
    const CLIPPY: &'static str = "clippy-driver";
    const CONFIG_DIRECTORY_VARIABLE: &'static str = "CLIPPY_CONF_DIR";
    const DEFAULT_CONFIG: &'static str = "clippy.toml";
    const EDITION: &'static str = "2024";
    const PROGRAM_CHOICES: [&'static str; 11] = [
        "unused_parens",
        "unused_variables",
        "clippy::double_parens",
        "clippy::if_same_then_else",
        "clippy::len_zero",
        "clippy::op_ref",
        "clippy::print_literal",
        "clippy::redundant_closure_call",
        "clippy::unnecessary_fold",
        "clippy::unnecessary_literal_unwrap",
        "clippy::vec_init_then_push",
    ];
    const UNFIXED: [&'static str; 0] = [];

    pub fn new(root: &'a Path, extension: &str) -> Self {
        Self {
            root,
            snapshot_suffix: format!(".{extension}.snap"),
        }
    }

    pub fn run(&self) -> Result<Vec<LintedProgram>, TaskFailure> {
        let directory = self.root.join(Self::WORK_DIRECTORY);
        fs::create_dir_all(&directory)
            .map_err(|error| TaskFailure::unwritable(&directory, error))?;
        Self::write_default_config(&directory)?;
        ParallelMap::on_every_core()
            .outcomes_in_order(&self.emitted_programs()?, |(fixture, program)| {
                Self::lint(&directory, fixture, program)
            })
            .into_iter()
            .filter_map(Result::transpose)
            .collect()
    }

    fn write_default_config(directory: &Path) -> Result<(), TaskFailure> {
        let config = directory.join(Self::DEFAULT_CONFIG);
        fs::write(&config, "").map_err(|error| TaskFailure::unwritable(&config, error))
    }

    fn emitted_programs(&self) -> Result<Vec<(String, String)>, TaskFailure> {
        let snapshots = self.root.join(Self::SNAPSHOTS);
        let entries =
            fs::read_dir(&snapshots).map_err(|error| TaskFailure::unreadable(&snapshots, error))?;
        let mut programs = Vec::new();
        for entry in entries {
            let path = entry
                .map_err(|error| TaskFailure::unreadable(&snapshots, error))?
                .path();
            let Some(fixture) = self.emit_fixture(&path) else {
                continue;
            };
            let text =
                fs::read_to_string(&path).map_err(|error| TaskFailure::unreadable(&path, error))?;
            if let Some(program) = Self::program(&text) {
                programs.push((fixture, program.to_string()));
            }
        }
        programs.sort();
        Ok(programs)
    }

    fn emit_fixture(&self, path: &Path) -> Option<String> {
        let name = path.file_name()?.to_str()?;
        if Self::is_emitted_by_cli_test(name) {
            return name.strip_suffix(Self::SNAPSHOT_SUFFIX).map(str::to_string);
        }
        name.strip_prefix(Self::EMIT_PREFIX)?
            .strip_suffix(&self.snapshot_suffix)
            .map(str::to_string)
    }

    fn is_emitted_by_cli_test(snapshot_name: &str) -> bool {
        snapshot_name
            .strip_prefix(Self::CLI_PREFIX)
            .and_then(|test_path| test_path.rsplit(Self::MODULE_SEPARATOR).next())
            .is_some_and(|test_name| test_name.starts_with(Self::EMITTED_TEST_START))
    }

    fn program(snapshot: &str) -> Option<&str> {
        snapshot
            .splitn(Self::HEADER_FENCES + 1, Self::FENCE)
            .nth(Self::HEADER_FENCES)
            .filter(|body| !body.starts_with(Self::DIAGNOSTIC_START))
    }

    fn lint(
        directory: &Path,
        fixture: &str,
        program: &str,
    ) -> Result<Option<LintedProgram>, TaskFailure> {
        let source = directory.join(format!("{fixture}.rs"));
        fs::write(&source, program).map_err(|error| TaskFailure::unwritable(&source, error))?;
        let output = Self::clippy(directory, &source)
            .output()
            .map_err(|error| TaskFailure::tool_missing(Self::CLIPPY, error))?;
        if output.status.success() {
            return Ok(None);
        }
        Ok(Some(LintedProgram {
            fixture: fixture.to_string(),
            warnings: String::from_utf8_lossy(&output.stderr).into_owned(),
        }))
    }

    fn clippy(directory: &Path, source: &Path) -> Command {
        let mut command = Command::new(Self::CLIPPY);
        command
            .args(["--edition", Self::EDITION, "--crate-type", "bin"])
            .args(["--crate-name", "emitted", "--emit", "metadata"])
            .args(["-D", "warnings"])
            .args(
                Self::PROGRAM_CHOICES
                    .iter()
                    .chain(&Self::UNFIXED)
                    .flat_map(|lint| ["-A", *lint]),
            )
            .env(Self::CONFIG_DIRECTORY_VARIABLE, directory)
            .arg("--out-dir")
            .arg(Self::own_output_directory(source))
            .arg(source);
        command
    }

    fn own_output_directory(source: &Path) -> PathBuf {
        source.with_extension("")
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::Path;

    use super::EmittedLints;
    use crate::temporary_repository::TemporaryRepository;

    struct EmittedLintsFixture;

    impl EmittedLintsFixture {
        const ROOT: &'static str = "/checkout";
        const EXTENSION: &'static str = "ldg";

        fn ledger() -> EmittedLints<'static> {
            EmittedLints::new(Path::new(Self::ROOT), Self::EXTENSION)
        }

        fn warned_fixtures(checkout: &TemporaryRepository) -> Vec<String> {
            EmittedLints::new(checkout.root(), Self::EXTENSION)
                .run()
                .expect("the emitted programs are linted")
                .into_iter()
                .map(|linted| linted.fixture)
                .collect()
        }

        fn write_snapshot(checkout: &TemporaryRepository, fixture: &str, program: &str) {
            checkout.write(
                &format!(
                    "crates/knave/tests/snapshots/stages__emit_fixtures@{fixture}.{}.snap",
                    Self::EXTENSION
                ),
                &format!("---\nsource: crates/knave/tests/stages.rs\n---\n{program}\n"),
            );
        }
    }

    #[test]
    fn only_emit_snapshots_name_a_fixture() {
        let emitted =
            Path::new("crates/knave/tests/snapshots/stages__emit_fixtures@person.ldg.snap");
        let checked =
            Path::new("crates/knave/tests/snapshots/stages__check_fixtures@person.ldg.snap");
        assert_eq!(
            EmittedLintsFixture::ledger().emit_fixture(emitted),
            Some("person".to_string())
        );
        assert_eq!(EmittedLintsFixture::ledger().emit_fixture(checked), None);
    }

    #[test]
    fn an_emitted_cli_snapshot_names_a_fixture() {
        let emitted =
            Path::new("crates/knave/tests/snapshots/cli__task__runner__emitted_task_runner.snap");
        let printed = Path::new(
            "crates/knave/tests/snapshots/cli__task__emitted_runner__task_prints_its_name.snap",
        );
        let ending_in_the_prefix =
            Path::new("crates/knave/tests/snapshots/task_cli__emitted_.snap");
        assert_eq!(
            EmittedLintsFixture::ledger().emit_fixture(emitted),
            Some("cli__task__runner__emitted_task_runner".to_string())
        );
        assert_eq!(EmittedLintsFixture::ledger().emit_fixture(printed), None);
        assert_eq!(
            EmittedLintsFixture::ledger().emit_fixture(ending_in_the_prefix),
            None
        );
    }

    #[test]
    fn the_snapshot_suffix_follows_the_language_extension() {
        let other_language =
            Path::new("crates/knave/tests/snapshots/stages__emit_fixtures@person.other.snap");
        assert_eq!(
            EmittedLintsFixture::ledger().emit_fixture(other_language),
            None
        );
    }

    #[test]
    fn the_program_follows_the_snapshot_header() {
        let snapshot = "---\nsource: crates/knave/tests/stages.rs\n---\nfn main() {}\n";
        assert_eq!(EmittedLints::program(snapshot), Some("fn main() {}\n"));
    }

    #[test]
    fn a_diagnostic_snapshot_holds_no_program() {
        let snapshot =
            "---\nsource: crates/knave/tests/stages.rs\n---\nerror[L0401]: mismatched types\n";
        assert_eq!(EmittedLints::program(snapshot), None);
    }

    #[test]
    fn names_each_warned_program_in_the_order_of_the_fixtures() {
        const WARNED: &str = "fn main() { let mut total = 1; println!(\"{total}\"); }";
        const CLEAN: &str = "fn main() {}";
        let checkout = TemporaryRepository::outside_git("emitted-lints");
        for (fixture, program) in [
            ("delta", WARNED),
            ("bravo", CLEAN),
            ("alpha", WARNED),
            ("charlie", WARNED),
        ] {
            EmittedLintsFixture::write_snapshot(&checkout, fixture, program);
        }
        assert_eq!(
            EmittedLintsFixture::warned_fixtures(&checkout),
            ["alpha", "charlie", "delta"]
        );
    }

    #[test]
    fn each_program_has_its_own_output_directory() {
        let directory = Path::new("/checkout/target/emitted-lints");
        let command = EmittedLints::clippy(directory, &directory.join("person.rs"));
        assert!(
            command
                .get_args()
                .any(|argument| argument == "/checkout/target/emitted-lints/person")
        );
    }

    #[test]
    fn lints_with_the_settings_of_its_work_directory() {
        let directory = Path::new("/checkout/target/emitted-lints");
        let command = EmittedLints::clippy(directory, &directory.join("person.rs"));
        let config_directory = command
            .get_envs()
            .find(|(variable, _)| *variable == OsStr::new(EmittedLints::CONFIG_DIRECTORY_VARIABLE))
            .and_then(|(_, value)| value);
        assert_eq!(config_directory, Some(directory.as_os_str()));
    }
}
