use knave::language::Language;

use crate::support::lints_fixture::LintsFixture;
use crate::support::projects::DOCUMENTED_PROJECT;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn doc_write_fails_on_a_denied_unmatched_link() {
    let (code, stderr) = LintsFixture::doc_write("deny");
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0802]"), "{stderr}");
}

#[test]
fn doc_write_prints_no_allowed_unmatched_link() {
    let (code, stderr) = LintsFixture::doc_write("allow");
    assert_eq!(code, Some(0), "{stderr}");
    assert!(!stderr.contains("L0802"), "{stderr}");
}

#[test]
fn doc_write_links_a_reexport_to_the_module_that_defines_it() {
    let sandbox = Sandbox::admitted("doc_write_reexport_home")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/a.knv", "(use b size)\n\n(export size)\n")
        .with_file(
            "src/b.knv",
            "(export size)\n\n(defn size () \"Counts.\" 1)\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(
        sandbox.contents("doc/a.md"),
        "# a\n\n\n## Re-exported names\n\n- [`size`](b.md#size)\n"
    );
}

#[test]
fn doc_write_keeps_the_defining_module_of_a_name_a_later_module_reexports() {
    let sandbox = Sandbox::admitted("doc_write_first_defining_home")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/a.knv", "(use c size)\n\n(export size)\n")
        .with_file(
            "src/c.knv",
            "(export size)\n\n(defn size () \"Counts.\" 1)\n",
        )
        .with_file("src/d.knv", "(use c size)\n\n(export size)\n");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(sandbox.contents("doc/c.md").contains("## `size`"));
    assert!(sandbox.contents("doc/a.md").contains("[`size`](c.md#size)"));
    assert!(sandbox.contents("doc/d.md").contains("[`size`](c.md#size)"));
}

#[test]
fn doc_write_links_a_name_outside_the_page_scope_by_its_module_path() {
    let sandbox = Sandbox::admitted("doc_write_qualified_link")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/a.knv",
            "(export tally)\n\n(defn tally () \"See [geometry/area/size].\" 2)\n",
        )
        .with_file(
            "src/geometry/area.knv",
            "(export size)\n\n(defn size () \"Counts.\" 1)\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    let page = sandbox.contents("doc/a.md");
    assert!(page.contains("\n\nSee [geometry/area/size](geometry/area.md#size).\n"));
}

#[test]
fn doc_write_links_a_name_in_scope_before_a_module_path() {
    let sandbox = Sandbox::admitted("doc_write_scope_before_path")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/a.knv",
            "(export shape)\n\n(defenum shape \"See [shape/circle].\" (circle f64))\n",
        )
        .with_file(
            "src/shape.knv",
            "(export circle)\n\n(defn circle () \"Draws.\" 1)\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    let page = sandbox.contents("doc/a.md");
    assert!(page.contains("\n\nSee [shape/circle](#shape%2Fcircle).\n"));
}

#[test]
fn doc_write_links_no_private_name_in_scope_to_a_module_path() {
    let sandbox = Sandbox::admitted("doc_write_private_before_path")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/a.knv",
            "(export tally)\n\n(defenum shape (circle f64))\n\n(defn tally () \"See [shape/circle].\" 2)\n",
        )
        .with_file(
            "src/shape.knv",
            "(export circle)\n\n(defn circle () \"Draws.\" 1)\n",
        );
    let doc = sandbox.compiler(&["doc", "--write"]);
    let stderr = doc.assert_exit_code(0).stderr();
    assert!(stderr.contains("`shape/circle` names no term"), "{stderr}");
    assert!(
        sandbox
            .contents("doc/a.md")
            .contains("\n\nSee [shape/circle].\n")
    );
}

#[test]
fn doc_write_links_a_bracketed_name_that_ends_a_line() {
    let sandbox = Sandbox::admitted("doc_write_line_end_link")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/a.knv",
            "(export size tally)\n\n(defn size () \"x [zzz]\" 1)\n\n(defn tally () \"see [size]\" 2)\n",
        );
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    let page = sandbox.contents("doc/a.md");
    assert!(page.contains("\n\nx [zzz]\n"));
    assert!(page.contains("\n\nsee [size](#size)\n"));
}

#[test]
fn doc_write_keeps_a_bracketed_name_that_matches_no_term_as_written() {
    let sandbox = Sandbox::with_unmatched_links("doc_write_unmatched_page");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    let page = sandbox.contents("doc/a.md");
    assert!(page.contains("\n\nReads the [optoin] from `text`.\n"));
}

#[test]
fn doc_write_warns_at_a_bracketed_name_that_matches_no_term() {
    let sandbox = Sandbox::with_unmatched_links("doc_write_unmatched_warning");
    let doc = sandbox.compiler(&["doc", "--write"]);
    assert_snapshot!(doc.assert_exit_code(0).stderr());
}
