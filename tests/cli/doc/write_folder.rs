use std::fs;
use std::os::unix::fs::PermissionsExt;

use knave::language::Language;

use crate::support::projects::{
    DOCUMENTED_PROJECT, HELPER_TASK, HELPER_TASK_TEST, PROJECT, ROOT_ENTRY, ROOT_ENTRY_PROJECT,
};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;
use crate::support::whole_project::WholeProject;

const AREA_SECTION: &str = "<a id=\"area\"></a>\n\n## `area`\n\n```knave\n(defn area (width height))\n\n(type area\n  (where ((a number)) (fn (a a) a)))\n```\n\nMultiplies two sides, as [option](https://knave-lang.org/docs/prelude/types/#option) does not.\n";

#[test]
fn doc_write_keeps_a_module_page_when_a_link_comes_first() {
    let sandbox = WholeProject::lint_gaps_linked_first("doc_write_link_first");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    for page in ["a-moves.md", "main.md", "moves.md"] {
        assert!(sandbox.directory.join("doc").join(page).is_file(), "{page}");
    }
}

#[test]
fn doc_write_walks_two_links_to_one_folder_once() {
    let sandbox = WholeProject::shared_module("doc_write_two_folder_links")
        .with_file("src/.shared/inner/spare.knv", WholeProject::UNUSED_FUNCTION);
    for link in ["src/first", "src/second"] {
        std::os::unix::fs::symlink(".shared/inner", sandbox.directory.join(link))
            .expect("the sandbox links a folder");
    }
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    let written = ["doc/first/spare.md", "doc/second/spare.md"]
        .iter()
        .filter(|page| sandbox.directory.join(page).is_file())
        .count();
    assert_eq!(written, 1);
}

#[test]
fn doc_write_writes_no_page_through_a_link_to_the_source_root() {
    let sandbox = WholeProject::shared_module("doc_write_root_link");
    std::os::unix::fs::symlink(".", sandbox.directory.join("src/loop"))
        .expect("the sandbox links a folder");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    assert!(sandbox.directory.join("doc/shapes.md").is_file());
    assert!(!sandbox.directory.join("doc/loop").exists());
}

#[test]
fn doc_write_writes_a_page_per_module_and_the_marker() {
    let sandbox = Sandbox::with_documented_project("doc_write_pages");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(
        sandbox.files_under("doc"),
        [".knave-doc", "geometry/area.md", "main.md"]
    );
    assert_eq!(
        sandbox.contents("doc/geometry/area.md"),
        format!("# geometry/area\n\n{AREA_SECTION}")
    );
}

#[test]
fn doc_write_removes_the_page_of_a_deleted_module() {
    let sandbox = Sandbox::with_documented_project("doc_write_deleted");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    let sandbox = sandbox.without_file("src/geometry/area.knv");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.files_under("doc"), [".knave-doc", "main.md"]);
}

#[test]
fn doc_write_refuses_a_folder_that_holds_other_files() {
    let sandbox = Sandbox::with_documented_project("doc_write_foreign")
        .with_file("site/content/install.md", "kept\n");
    let write = sandbox.compiler(&["doc", "--write", "--output", "site/content"]);
    assert_eq!(
        write.assert_exit_code(2).stderr(),
        "error: `site/content` holds files that `knave doc --write` did not write\nhelp: name an empty folder with `--output`, or empty `site/content`\n"
    );
    assert_eq!(sandbox.files_under("site/content"), ["install.md"]);
    assert_eq!(sandbox.contents("site/content/install.md"), "kept\n");
}

#[test]
fn doc_write_writes_into_an_empty_output_folder() {
    let sandbox = Sandbox::with_documented_project("doc_write_empty_output");
    fs::create_dir_all(sandbox.directory.join("pages")).expect("the sandbox makes folders");
    sandbox
        .compiler(&["doc", "--write", "--output", "pages"])
        .assert_silent_success();
    assert_eq!(
        sandbox.files_under("pages"),
        [".knave-doc", "geometry/area.md", "main.md"]
    );
}

#[test]
fn doc_write_reports_an_output_that_is_a_file() {
    let sandbox = Sandbox::with_documented_project("doc_write_file_output");
    let write = sandbox.compiler(&["doc", "--write", "--output", "project.knv"]);
    assert!(
        write
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot write the pages into `project.knv`: "),
        "{}",
        write.stderr()
    );
}

#[test]
fn doc_write_reports_a_folder_it_cannot_write() {
    let sandbox = Sandbox::with_documented_project("doc_write_read_only");
    let folder = sandbox.directory.join("pages");
    fs::create_dir_all(&folder).expect("the sandbox makes folders");
    fs::set_permissions(&folder, fs::Permissions::from_mode(Sandbox::READ_ONLY))
        .expect("the sandbox marks folders read-only");
    let write = sandbox.compiler(&["doc", "--write", "--output", "pages"]);
    fs::set_permissions(&folder, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox restores the folder");
    assert!(
        write
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot write the pages into `pages`: "),
        "{}",
        write.stderr()
    );
}

#[test]
fn doc_write_reads_a_project_whose_entry_sits_at_its_root() {
    let sandbox = Sandbox::admitted("doc_write_root_entry")
        .with_file(&Language::project_file_name(), ROOT_ENTRY_PROJECT)
        .with_file("main.knv", ROOT_ENTRY);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.files_under("doc"), [".knave-doc", "main.md"]);
}

#[test]
fn doc_write_leaves_out_the_tasks_and_tests_folders() {
    let sandbox = Sandbox::admitted("doc_write_tasks_and_tests")
        .with_file(&Language::project_file_name(), ROOT_ENTRY_PROJECT)
        .with_file("main.knv", ROOT_ENTRY)
        .with_file("tasks/build.knv", HELPER_TASK)
        .with_file("tests/build.knv", HELPER_TASK_TEST);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.files_under("doc"), [".knave-doc", "main.md"]);
}

#[test]
fn doc_write_leaves_out_a_library_inside_the_project() {
    let sandbox = Sandbox::admitted("doc_write_inner_library")
        .with_file(&Language::project_file_name(), ROOT_ENTRY_PROJECT)
        .with_file("main.knv", ROOT_ENTRY)
        .with_file("vendor/hints/project.knv", "(defproject hints)\n")
        .with_file(
            "vendor/hints/src/lib.knv",
            "(use labels label)\n\n(export hint)\n\n(def hint label)\n",
        )
        .with_file(
            "vendor/hints/src/labels.knv",
            "(export label)\n\n(def label 1)\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.files_under("doc"), [".knave-doc", "main.md"]);
}

#[test]
fn doc_write_stays_inside_the_source_root() {
    let sandbox = Sandbox::with_documented_project("doc_write_outside_link")
        .with_file("elsewhere/far.knv", "(export far)\n\n(def far 1)\n");
    std::os::unix::fs::symlink(
        sandbox.directory.join("elsewhere"),
        sandbox.directory.join("src/linked"),
    )
    .expect("the sandbox makes links");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(
        sandbox.files_under("doc"),
        [".knave-doc", "geometry/area.md", "main.md"]
    );
}

#[test]
fn doc_write_reads_only_source_files_outside_hidden_folders() {
    let sandbox = Sandbox::with_documented_project("doc_write_hidden")
        .with_file("src/.cache/old.knv", "(export old)\n\n(def old 1)\n")
        .with_file("src/notes.txt", "(export notes)\n");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(
        sandbox.files_under("doc"),
        [".knave-doc", "geometry/area.md", "main.md"]
    );
}

#[test]
fn doc_write_refuses_a_file_that_cannot_be_a_module() {
    let sandbox =
        Sandbox::with_documented_project("doc_write_unnamable").with_file("src/odd name.knv", "");
    let write = sandbox.compiler(&["doc", "--write"]);
    assert_eq!(
        write.assert_exit_code(2).stderr(),
        "error: `src/odd name.knv` cannot be a module, because a module path cannot hold a space, a parenthesis, a quote or a semicolon\nhelp: rename the file\n"
    );
}

#[test]
fn doc_write_refuses_a_file_that_takes_a_library_module() {
    let sandbox = Sandbox::admitted("doc_write_library_module")
        .with_fixture_tree("libraries")
        .with_file(
            "tested-app/src/hints.knv",
            "(export shadowed)\n(defn shadowed () 1)\n",
        );
    let write = sandbox.compiler_in("tested-app", &["doc", "--write"]);
    assert_snapshot!(write.assert_exit_code(1).stderr());
    assert!(!sandbox.directory.join("tested-app/doc").exists());
}

#[test]
fn doc_write_refuses_a_file_that_takes_a_compiler_module() {
    let sandbox = Sandbox::with_documented_project("doc_write_compiler_module")
        .with_file("src/prelude/extra.knv", "");
    let write = sandbox.compiler(&["doc", "--write"]);
    assert!(
        write.assert_exit_code(1).stderr().contains("error[L0257]"),
        "{}",
        write.stderr()
    );
    assert!(!sandbox.directory.join("doc").exists());
}

#[test]
fn doc_write_refuses_a_module_the_entry_program_does_not_load() {
    let sandbox = Sandbox::admitted("doc_write_unloaded_fallback")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/unused.knv", "(export nothing)\n(def nothing none)\n")
        .with_file("src/main.knv", "(defn main () (println \"hi\"))\n");
    let write = sandbox.compiler(&["doc", "--write"]);
    let error = write.assert_exit_code(1).stderr();
    assert!(error.contains("error[L0407]"), "{error}");
    assert!(error.contains("src/unused.knv:2:14"), "{error}");
    assert!(!sandbox.directory.join("doc").exists());
}

#[test]
fn doc_write_outside_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("doc_write_no_project");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(2);
}

#[test]
fn doc_write_takes_no_term() {
    let sandbox = Sandbox::admitted("doc_write_term");
    let write = sandbox.compiler(&["doc", "--write", "defn"]);
    assert_eq!(
        write.assert_exit_code(2).stderr().lines().next(),
        Some("error: the argument '--write' cannot be used with '[TERM]'")
    );
}

#[test]
fn doc_write_with_a_linked_folder_inside_the_source_root_loads_each_file_once() {
    let sandbox = Sandbox::admitted("doc_write_linked_folder")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file(
            "src/main.knv",
            "(use shapes/box area)\n\n(defn main () (prn (area 2)))\n",
        )
        .with_file(
            "src/shapes/box.knv",
            "(export area)\n\n(defn area (side) (* side side))\n",
        );
    std::os::unix::fs::symlink("shapes", sandbox.directory.join("src/alias"))
        .expect("the sandbox can hold a symbolic link");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
}

#[test]
fn doc_write_of_a_module_written_through_a_linked_folder_finds_it() {
    let sandbox = Sandbox::admitted("doc_write_module_through_link")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file(
            "src/main.knv",
            "(use alias/box area)\n\n(defn main () (prn (area 2)))\n",
        )
        .with_file(
            "src/shapes/box.knv",
            "(export area)\n\n(defn area (side) (* side side))\n",
        );
    std::os::unix::fs::symlink("shapes", sandbox.directory.join("src/alias"))
        .expect("the sandbox can hold a symbolic link");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
}
