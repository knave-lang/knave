use crate::support::{GuidePage, LintDefaultLevels};

struct SampleLevels;

impl SampleLevels {
    const ROWS: &str = "| Code | Name | Default | Reports |\n|---|---|---|---|\n\
        | `L0801` | `unused-binding` | `deny` | A binding. |\n";
    const ENTRIES: &str = "(def limit 3)\n(lint-default unused-binding deny)\n";

    fn mismatches(rows: &str, entries: &str) -> Vec<String> {
        LintDefaultLevels::new(&GuidePage::new("lints.md", rows), entries).mismatches()
    }
}

#[test]
fn reference_lint_rows_show_the_default_level_of_each_entry() {
    let mismatches = LintDefaultLevels::written().mismatches();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn reference_lint_row_that_agrees_with_its_entry_is_accepted() {
    assert!(SampleLevels::mismatches(SampleLevels::ROWS, SampleLevels::ENTRIES).is_empty());
}

#[test]
fn reference_lint_row_with_another_level_is_named_beside_its_entry() {
    let entries = SampleLevels::ENTRIES.replace("deny", "warn");
    assert_eq!(
        SampleLevels::mismatches(SampleLevels::ROWS, &entries),
        [
            "docs/language/lints.md gives `unused-binding` the default `deny`, which no entry of prelude/lint.knv states",
            "prelude/lint.knv gives `unused-binding` the default `warn`, which no row of docs/language/lints.md shows",
        ]
    );
}

#[test]
fn reference_lint_row_without_an_entry_is_named() {
    assert_eq!(
        SampleLevels::mismatches(SampleLevels::ROWS, ""),
        [
            "docs/language/lints.md gives `unused-binding` the default `deny`, which no entry of prelude/lint.knv states"
        ]
    );
}

#[test]
fn reference_lint_entry_without_a_row_is_named() {
    assert_eq!(
        SampleLevels::mismatches("", SampleLevels::ENTRIES),
        [
            "prelude/lint.knv gives `unused-binding` the default `deny`, which no row of docs/language/lints.md shows"
        ]
    );
}
