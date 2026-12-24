use crate::support::{GuidePage, LanguageRules};

struct SampleRules;

impl SampleRules {
    const LOANS: &str = "docs/language/loans.md";
    const INDEX_OF_LOANS: &str =
        "# Rules\n\n| File | Holds |\n| --- | --- |\n| [loans](language/loans.md) | borrows |\n";

    fn indexed_by(index: &str) -> LanguageRules {
        Self::of(index, "# Loans\n")
    }

    fn with_loans(text: &str) -> LanguageRules {
        Self::of(Self::INDEX_OF_LOANS, text)
    }

    fn of(index: &str, loans: &str) -> LanguageRules {
        let bindings = GuidePage::new(
            "docs/reference/bindings.md",
            "# Bindings\n\n## Change a binding with `set!`\n\n### What may sit below its use\n",
        );
        LanguageRules::new(
            GuidePage::new(LanguageRules::INDEX, index),
            vec![GuidePage::new(Self::LOANS, loans)],
            vec![bindings],
        )
    }
}

#[test]
fn reference_language_index_has_one_row_for_each_file() {
    let rules = LanguageRules::written();
    let mismatches = [rules.files_without_one_row(), rules.rows_without_a_file()].concat();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn reference_links_from_the_language_rules_resolve() {
    let broken = LanguageRules::written().broken_links();
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn reference_language_file_without_a_row_is_named() {
    assert_eq!(
        SampleRules::indexed_by("See [loans](language/loans.md).\n").files_without_one_row(),
        ["docs/language.md has 0 rows for `docs/language/loans.md`: give each file one row"]
    );
}

#[test]
fn reference_language_file_with_two_rows_is_named() {
    let row = "| [loans](language/loans.md) | borrows |\n";
    assert_eq!(
        SampleRules::indexed_by(&row.repeat(2)).files_without_one_row(),
        ["docs/language.md has 2 rows for `docs/language/loans.md`: give each file one row"]
    );
}

#[test]
fn reference_language_row_without_a_file_is_named() {
    let rules = SampleRules::indexed_by(
        "| [loans](language/loans.md) | borrows |\n| [moves](language/moves.md) | moves |\n",
    );
    assert_eq!(
        rules.rows_without_a_file(),
        [
            "docs/language.md has a row for `docs/language/moves.md`, which is no file of docs/language"
        ]
    );
    assert!(rules.files_without_one_row().is_empty());
}

#[test]
fn reference_link_from_a_language_file_resolves_to_a_page_and_to_each_heading_level() {
    let rules = SampleRules::with_loans(
        "# Loans\n\n## Borrows\n\n[a](#borrows) [b](loans.md#borrows) [c](../language.md#rules) \
         [d](../reference/bindings.md#change-a-binding-with-set) \
         [e](../reference/bindings.md#what-may-sit-below-its-use) [f](../reference/bindings.md)\n",
    );
    assert_eq!(rules.broken_links(), Vec::<String>::new());
}

#[test]
fn reference_link_from_a_language_file_that_does_not_resolve_names_the_file() {
    let rules = SampleRules::with_loans(
        "# Loans\n\n[a](#moves) [b](moves.md) [c](../reference/bindings.md#change-a-name) \
         [d](../reference/types.md)\n",
    );
    assert_eq!(
        rules.broken_links(),
        [
            "docs/language/loans.md links to `#moves`, which names no page or heading",
            "docs/language/loans.md links to `moves.md`, which names no page or heading",
            "docs/language/loans.md links to `../reference/bindings.md#change-a-name`, which names no page or heading",
            "docs/language/loans.md links to `../reference/types.md`, which names no page or heading",
        ]
    );
}

#[test]
fn reference_link_from_a_language_file_without_the_page_extension_names_the_file() {
    let rules = SampleRules::with_loans("[a](loans#loans) [b](../reference/bindings)\n");
    assert_eq!(
        rules.broken_links(),
        [
            "docs/language/loans.md links to `loans#loans`, which names no page or heading",
            "docs/language/loans.md links to `../reference/bindings`, which names no page or heading",
        ]
    );
}

#[test]
fn reference_link_from_the_language_index_that_does_not_resolve_names_the_index() {
    assert_eq!(
        SampleRules::indexed_by("[a](reference/bindings.md#change-a-name)\n").broken_links(),
        [
            "docs/language.md links to `reference/bindings.md#change-a-name`, which names no page or heading"
        ]
    );
}

#[test]
fn reference_link_from_the_language_index_with_the_wrong_folder_names_the_index() {
    assert_eq!(
        SampleRules::indexed_by("[a](loans.md)\n").broken_links(),
        ["docs/language.md links to `loans.md`, which names no page or heading"]
    );
}

#[test]
fn reference_link_from_a_language_file_with_the_wrong_folder_names_the_file() {
    let rules = SampleRules::with_loans(
        "# Loans\n\n[a](../loans.md#loans) [b](../../reference/bindings.md) \
         [c](../../../rfcs/0054-infer.md)\n",
    );
    assert_eq!(
        rules.broken_links(),
        [
            "docs/language/loans.md links to `../loans.md#loans`, which names no page or heading",
            "docs/language/loans.md links to `../../reference/bindings.md`, which names no page or heading",
            "docs/language/loans.md links to `../../../rfcs/0054-infer.md`, which names no page or heading",
        ]
    );
}

#[test]
fn reference_link_from_a_language_file_to_an_existing_file_or_the_web_is_accepted() {
    let rules = SampleRules::with_loans(
        "[a](../../rfcs/0054-infer.md#decision) [b](https://example.invalid/moves.md) \
         `items[0](moves)`\n",
    );
    assert_eq!(rules.broken_links(), Vec::<String>::new());
}
