use std::fs;
use std::path::Path;

use knave::cli::ReferencePages;
use knave::language::Language;

use crate::support::sandbox::Sandbox;

const PRELUDE_PAGES: [&str; 27] = [
    "assoc",
    "cases",
    "definers",
    "documentation",
    "foreign",
    "function",
    "io",
    "iterator",
    "lint",
    "logic",
    "macros",
    "map",
    "number",
    "option",
    "ownership",
    "pair",
    "place",
    "project-file",
    "result",
    "sequence",
    "struct",
    "syntax",
    "task",
    "test",
    "text",
    "types",
    "vec",
];
const FOR_EACH_HEADER_BLOCK: &str = "```knave\n(for-each items function)\n\n(type for-each\n  (where (a)\n    (fn ((iterator a) (fn (a) unit)) unit)))\n```\n";
const UNWRAP_OR_SECTION: &str = "<a id=\"unwrap-or\"></a>\n\n## `unwrap-or`\n\n```knave\n(unwrap-or option default)\n\n(type unwrap-or\n  (where (a) (fn ((option a) a) a)))\n```\n";
const PRELUDE_REEXPORT: &str = "## Re-exported names\n\n- [`*`](prelude/number.md#%2A)\n";
const VEC_REEXPORT: &str = "- [`vec`](../prelude/types.md#vec)\n";

#[test]
fn doc_write_prelude_gives_two_names_of_one_type_one_section() {
    let sandbox = Sandbox::admitted("doc_write_prelude_int");
    sandbox
        .compiler(&["doc", "--write", "--prelude"])
        .assert_silent_success();
    let page = sandbox.contents("doc/prelude.md");
    assert!(page.contains("<a id=\"int\"></a>\n<a id=\"i64\"></a>\n\n## `int`\n"));
    assert!(page.contains("```\n\nAlso written `i64`.\n\n"));
    assert!(page.contains("<a id=\"float\"></a>\n<a id=\"f64\"></a>\n\n## `float`\n"));
    assert!(page.contains("```\n\nAlso written `f64`.\n\n"));
    assert!(!page.contains("## `f64`"));
    assert!(!page.contains("## `i64`"));
}

#[test]
fn doc_write_prelude_gives_a_term_of_two_modules_to_the_first_embedded_one() {
    let sandbox = Sandbox::admitted("doc_write_prelude_owner");
    sandbox
        .compiler(&["doc", "--write", "--prelude"])
        .assert_silent_success();
    let section = "## `hash-map`\n";
    assert!(sandbox.contents("doc/prelude/types.md").contains(section));
    assert!(!sandbox.contents("doc/prelude/map.md").contains(section));
}

#[test]
fn doc_write_prelude_writes_a_page_per_public_prelude_module() {
    let sandbox = Sandbox::admitted("doc_write_prelude");
    sandbox
        .compiler(&["doc", "--write", "--prelude"])
        .assert_silent_success();
    let pages: Vec<String> = PRELUDE_PAGES
        .iter()
        .map(|page| format!("prelude/{page}.md"))
        .collect();
    let mut expected = [
        vec![".knave-doc".to_string(), "prelude.md".to_string()],
        pages,
    ]
    .concat();
    expected.sort();
    assert_eq!(sandbox.files_under("doc"), expected);
    assert!(
        sandbox
            .contents("doc/prelude/option.md")
            .contains(UNWRAP_OR_SECTION)
    );
    assert!(
        sandbox
            .contents("doc/prelude/iterator.md")
            .contains(FOR_EACH_HEADER_BLOCK)
    );
    assert!(
        sandbox
            .contents("doc/prelude.md")
            .contains(PRELUDE_REEXPORT)
    );
    assert!(
        sandbox
            .contents("doc/prelude/vec.md")
            .contains(VEC_REEXPORT)
    );
}

#[test]
fn doc_write_errors_writes_the_index_and_a_page_per_code() {
    let sandbox = Sandbox::admitted("doc_write_errors");
    sandbox
        .compiler(&["doc", "--write", "--errors"])
        .assert_silent_success();
    let files = sandbox.files_under("doc");
    assert!(files.contains(&"errors.md".to_string()));
    assert!(files.contains(&"errors/L0501.md".to_string()));
    assert!(files.contains(&"errors/L0108.md".to_string()));
    assert!(!files.contains(&"prelude.md".to_string()));
    let index = sandbox.contents("doc/errors.md");
    assert!(index.contains("| [L0501](errors/L0501.md) | use after move |\n"));
    assert!(index.contains("| [L0108](errors/L0108.md) | list too deep |\n"));
    let page = sandbox.contents("doc/errors/L0501.md");
    assert!(page.starts_with("# L0501: use after move\n\n"));
}

#[test]
fn doc_write_errors_writes_a_lint_rule_s_docstring_as_its_code_page() {
    let sandbox = Sandbox::admitted("doc_write_errors_rule");
    sandbox
        .compiler(&["doc", "--write", "--errors"])
        .assert_silent_success();
    let index = sandbox.contents("doc/errors.md");
    assert!(index.contains("| [L0801](errors/L0801.md) | unused binding |\n"));
    let page = sandbox.contents("doc/errors/L0801.md");
    assert!(
        page.starts_with("# L0801: unused binding\n\nReports a local binding that nothing reads")
    );
    assert!(page.contains("## Erroneous example\n\n```knave\n"));
}

#[test]
fn doc_write_errors_beside_the_prelude_writes_both() {
    let sandbox = Sandbox::admitted("doc_write_errors_prelude");
    sandbox
        .compiler(&["doc", "--write", "--prelude", "--errors"])
        .assert_silent_success();
    let files = sandbox.files_under("doc");
    assert!(files.contains(&"prelude.md".to_string()));
    assert!(files.contains(&"errors.md".to_string()));
}

struct ReferenceSources {
    pages: Vec<(String, String)>,
}

impl ReferenceSources {
    fn written() -> Self {
        let mut pages: Vec<(String, String)> = fs::read_dir(ReferencePages::FOLDER)
            .expect("the reference folder is readable")
            .map(|entry| entry.expect("the reference folder lists").path())
            .map(|path| Self::page_of(&path))
            .collect();
        pages.sort();
        Self { pages }
    }

    fn page_of(path: &Path) -> (String, String) {
        let name = path.file_stem().expect("a page has a name");
        let text = fs::read_to_string(path).expect("a reference page is readable");
        (ReferencePages::written_file(&name.to_string_lossy()), text)
    }

    fn written_files(&self) -> Vec<String> {
        self.pages.iter().map(|(file, _)| file.clone()).collect()
    }

    fn sources(&self) -> &[(String, String)] {
        &self.pages
    }
}

#[test]
fn doc_write_reference_writes_the_index_and_each_page() {
    let sandbox = Sandbox::admitted("doc_write_reference");
    sandbox
        .compiler(&["doc", "--write", "--reference", "--output", "pages"])
        .assert_silent_success();
    let reference = ReferenceSources::written();
    let written: Vec<String> = sandbox
        .files_under("pages")
        .into_iter()
        .filter(|file| !file.starts_with('.'))
        .collect();
    assert_eq!(
        written,
        reference.written_files(),
        "list each page of {} in `ReferencePages::PAGES` in src/cli/reference_pages.rs",
        ReferencePages::FOLDER
    );
    for (written_file, source) in reference.sources() {
        assert_eq!(&sandbox.contents(&format!("pages/{written_file}")), source);
    }
}

#[test]
fn doc_write_reference_writes_the_index_as_reference_md() {
    let sandbox = Sandbox::admitted("doc_write_reference_index");
    sandbox
        .compiler(&["doc", "--write", "--reference", "--output", "pages"])
        .assert_silent_success();
    let files = sandbox.files_under("pages");
    assert!(files.contains(&"reference.md".to_string()), "{files:?}");
    assert!(
        sandbox
            .contents("pages/reference.md")
            .starts_with("# Language reference\n")
    );
}

#[test]
fn doc_write_reference_beside_the_prelude_and_errors_writes_all_three() {
    let sandbox = Sandbox::admitted("doc_write_reference_prelude_errors");
    sandbox
        .compiler(&[
            "doc",
            "--write",
            "--prelude",
            "--errors",
            "--reference",
            "--output",
            "pages",
        ])
        .assert_silent_success();
    let files = sandbox.files_under("pages");
    for written in [
        "prelude.md",
        "prelude/syntax.md",
        "errors.md",
        "errors/L0501.md",
    ] {
        assert!(files.contains(&written.to_string()), "{written} is missing");
    }
    for written in ReferenceSources::written().written_files() {
        assert!(files.contains(&written), "{written} is missing");
    }
}

#[test]
fn doc_write_prelude_ignores_a_broken_project_file() {
    let sandbox = Sandbox::admitted("doc_write_prelude_broken_project")
        .with_file(&Language::project_file_name(), "(defproject\n")
        .with_file("src/notes.knv", "");
    sandbox
        .compiler_in("src", &["doc", "--write", "--prelude"])
        .assert_silent_success();
    assert!(sandbox.directory.join("doc/prelude/option.md").is_file());
}
