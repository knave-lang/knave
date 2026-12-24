use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use knave::language::Language;

use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn add_writes_a_crate_with_the_version_cargo_picks_and_its_features() {
    let sandbox = Sandbox::admitted("add_crate").with_fake_registry();
    sandbox
        .compiler_with_registry(&["add", "fake-json", "--features", "derive,std"])
        .assert_silent_success();
    assert_snapshot!(sandbox.project_file_text());
    sandbox.compiler(&["check"]).assert_silent_success();
}

#[test]
fn add_keeps_the_features_a_listed_crate_has() {
    let sandbox = Sandbox::admitted("add_listed_crate").with_fake_registry();
    sandbox
        .compiler_with_registry(&["add", "fake-json", "--features", "derive"])
        .assert_silent_success();
    sandbox
        .compiler_with_registry(&["add", "fake-json", "--features", "std"])
        .assert_silent_success();
    assert!(
        sandbox
            .project_file_text()
            .contains(":features (\"derive\" \"std\")")
    );
}

#[test]
fn add_of_a_crate_cargo_cannot_find_prints_cargo_text() {
    let sandbox = Sandbox::admitted("add_unknown_crate").with_fake_registry();
    let stderr = sandbox
        .compiler_with_registry(&["add", "no-such-crate"])
        .assert_exit_code(2)
        .stderr();
    assert!(
        stderr.starts_with("error: the crate `no-such-crate` could not be found"),
        "{stderr}"
    );
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn add_outside_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("add_outside_project");
    assert_snapshot!(
        sandbox
            .compiler(&["add", "fake-json"])
            .assert_exit_code(2)
            .stderr()
    );
}

#[test]
fn add_without_cargo_is_an_environment_error() {
    let sandbox = Sandbox::admitted("add_no_cargo").with_fake_registry();
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["add", "fake-json"]);
    command.env("PATH", sandbox.directory.join("no-tools"));
    let stderr = Outcome::of(&mut command).assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot run cargo, which finds the version of a crate to add: "),
        "{stderr}"
    );
}

#[test]
fn add_with_dev_writes_the_crate_into_dev_dependencies() {
    let sandbox = Sandbox::admitted("add_dev_crate").with_fake_registry();
    sandbox
        .compiler_with_registry(&["add", "--dev", "fake-json", "--features", "std"])
        .assert_silent_success();
    assert_snapshot!(sandbox.project_file_text());
}

#[test]
fn add_with_dev_refuses_a_path_crate_listed_in_dev_dependencies() {
    let sandbox = Sandbox::admitted("add_dev_path_crate")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo (dev-dependencies (fake-json :path \"../fake-json\")))\n",
        );
    let stderr = sandbox
        .compiler_with_registry(&["add", "--dev", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: `fake-json` is listed with `:path`\nhelp: run `knave remove --dev fake-json` first to switch it to a version\n"
    );
}

#[test]
fn add_with_dev_refuses_a_path_crate_listed_in_dependencies() {
    let sandbox = Sandbox::admitted("add_dev_over_path_dependency")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo (dependencies (fake-json :path \"../fake-json\")))\n",
        );
    let stderr = sandbox
        .compiler_with_registry(&["add", "--dev", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: `fake-json` is listed with `:path`\nhelp: run `knave remove fake-json` first to switch it to a version\n"
    );
}

#[test]
fn add_with_dev_keeps_the_features_of_the_dev_entry() {
    let sandbox = Sandbox::admitted("add_dev_beside_dependency")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo\n  (dependencies (fake-json \"1.0\"))\n  (dev-dependencies (fake-json \"1.0\" :features (\"std\"))))\n",
        );
    sandbox
        .compiler_with_registry(&["add", "--dev", "fake-json"])
        .assert_silent_success();
    assert_snapshot!(sandbox.project_file_text());
}

#[test]
fn add_of_a_feature_a_crate_already_has_lists_it_once() {
    let sandbox = Sandbox::admitted("add_same_feature").with_fake_registry();
    for _ in 0..2 {
        sandbox
            .compiler_with_registry(&["add", "fake-json", "--features", "derive"])
            .assert_silent_success();
    }
    assert!(
        sandbox
            .project_file_text()
            .contains(":features (\"derive\")")
    );
}

#[test]
fn add_of_a_feature_cargo_cannot_find_prints_cargo_text() {
    let sandbox = Sandbox::admitted("add_unknown_feature").with_fake_registry();
    let add = sandbox.compiler_with_registry(&["add", "fake-json", "--features", "nope"]);
    let stderr = add.assert_exit_code(2).stderr();
    assert!(stderr.contains("nope"), "{stderr}");
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn add_of_a_name_that_is_not_a_crate_name_is_a_usage_error() {
    let sandbox = Sandbox::admitted("add_bad_name").with_fake_registry();
    for name in ["--path=x", "a b", "fake-json@1.4", "-quiet"] {
        let stderr = sandbox
            .compiler_with_registry(&["add", "--", name])
            .assert_exit_code(2)
            .stderr();
        assert_eq!(stderr, format!("error: `{name}` is not a crate name\n"));
    }
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn add_of_a_value_that_is_not_a_feature_name_is_a_usage_error() {
    let sandbox = Sandbox::admitted("add_bad_feature").with_fake_registry();
    for feature in ["derive std", "a/b/c", "/derive", "-x", "--dry-run"] {
        let value = format!("--features={feature}");
        let add = sandbox.compiler_with_registry(&["add", "fake-json", &value]);
        assert_eq!(
            add.assert_exit_code(2).stderr(),
            format!("error: `{feature}` is not a feature name\n")
        );
    }
    sandbox
        .compiler_with_registry(&["add", "fake-json", "--features", "serde/std"])
        .assert_exit_code(2);
}

#[test]
fn add_of_a_crate_listed_with_a_path_is_a_usage_error() {
    let project = "(defproject demo (dependencies (fake-json :path \"../fake-json\")))\n";
    let sandbox = Sandbox::admitted("add_path_crate")
        .with_fake_registry()
        .with_file(&Language::project_file_name(), project);
    let add = sandbox.compiler_with_registry(&["add", "fake-json"]);
    assert_snapshot!(add.assert_exit_code(2).stderr());
    assert_eq!(sandbox.project_file_text(), project);
}

#[test]
fn add_without_a_temporary_directory_is_an_environment_error() {
    let sandbox = Sandbox::admitted("add_no_temporary_directory").with_fake_registry();
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["add", "fake-json"]);
    command
        .env("CARGO_HOME", sandbox.directory.join("cargo-home"))
        .env(
            Sandbox::TEMPORARY_DIRECTORY_VARIABLE,
            sandbox.directory.join("missing"),
        );
    let stderr = Outcome::of(&mut command).assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot write a scratch manifest for cargo: "),
        "{stderr}"
    );
}

#[test]
fn add_to_a_project_in_a_read_only_directory_reports_the_file() {
    let sandbox = Sandbox::admitted("add_read_only_project").with_fake_registry();
    fs::set_permissions(
        &sandbox.directory,
        fs::Permissions::from_mode(Sandbox::UNWRITABLE_DIRECTORY),
    )
    .expect("the sandbox sets permissions");
    let add = sandbox.compiler_with_registry(&["add", "fake-json"]);
    fs::set_permissions(
        &sandbox.directory,
        fs::Permissions::from_mode(Sandbox::EXECUTABLE),
    )
    .expect("the sandbox sets permissions");
    let stderr = add.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with(&format!(
            "error: cannot write `{}`: ",
            Language::project_file_name()
        )),
        "{stderr}"
    );
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn add_writes_the_crate_name_cargo_wrote() {
    let sandbox = Sandbox::admitted("add_translated_name").with_fake_registry();
    sandbox
        .compiler_with_translating_cargo(&["add", "fake-json"])
        .assert_silent_success();
    assert_eq!(
        sandbox.project_file_text(),
        "(defproject demo (dependencies (fake_json \"1.0.0\")))\n"
    );
}

#[test]
fn add_refuses_a_path_crate_listed_under_the_name_cargo_wrote() {
    let project = "(defproject demo (dependencies (fake_json :path \"../fake-json\")))\n";
    let sandbox = Sandbox::admitted("add_translated_path_crate")
        .with_fake_registry()
        .with_file(&Language::project_file_name(), project);
    let stderr = sandbox
        .compiler_with_translating_cargo(&["add", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert!(
        stderr.starts_with("error: `fake_json` is listed with `:path`"),
        "{stderr}"
    );
    assert_eq!(sandbox.project_file_text(), project);
}

#[test]
fn add_keeps_the_project_file_link_and_mode() {
    let sandbox = Sandbox::admitted("add_linked_project").with_fake_registry();
    let real = sandbox.directory.join("real-project.knv");
    fs::rename(sandbox.directory.join(Language::project_file_name()), &real)
        .expect("the sandbox renames files");
    std::os::unix::fs::symlink(
        "real-project.knv",
        sandbox.directory.join(Language::project_file_name()),
    )
    .expect("the sandbox accepts symbolic links");
    fs::set_permissions(&real, fs::Permissions::from_mode(Sandbox::PRIVATE_FILE))
        .expect("the sandbox sets permissions");
    sandbox
        .compiler_with_registry(&["add", "fake-json"])
        .assert_silent_success();
    let link = fs::symlink_metadata(sandbox.directory.join(Language::project_file_name()))
        .expect("the link stays");
    assert!(link.file_type().is_symlink());
    let mode = fs::metadata(&real)
        .expect("the file stays")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, Sandbox::PRIVATE_FILE);
    assert!(
        fs::read_to_string(&real)
            .expect("the file is readable")
            .contains("fake-json")
    );
}

#[test]
fn add_when_cargo_writes_no_version_is_an_environment_error() {
    let sandbox = Sandbox::admitted("add_versionless").with_fake_registry();
    let add = sandbox.compiler_with_fake_cargo(Sandbox::VERSIONLESS_CARGO, &["add", "fake-json"]);
    assert_eq!(
        add.assert_exit_code(2).stderr(),
        "error: cargo added `fake-json` without a version\n"
    );
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}
