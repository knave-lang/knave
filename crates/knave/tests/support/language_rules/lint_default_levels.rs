use std::collections::BTreeSet;
use std::path::Path;

use knave::reader::{Form, Reader};
use knave::source::SourceMap;

use super::guide_page::GuidePage;

pub struct LintDefaultLevels {
    page: BTreeSet<(String, String)>,
    prelude: BTreeSet<(String, String)>,
}

impl LintDefaultLevels {
    const PAGE: &str = "docs/language/lints.md";
    const PRELUDE: &str = "prelude/lint.knv";
    const LINT_ROW_START: &str = "| `L";
    const DEFAULT_ENTRY: &str = "lint-default";

    pub fn written() -> Self {
        let prelude = std::fs::read_to_string(Self::PRELUDE).expect("the lint module is readable");
        Self::new(&GuidePage::read(Path::new(Self::PAGE)), &prelude)
    }

    pub fn new(page: &GuidePage, prelude: &str) -> Self {
        Self {
            page: Self::levels_of_page(page),
            prelude: Self::levels_of_prelude(prelude),
        }
    }

    fn levels_of_page(page: &GuidePage) -> BTreeSet<(String, String)> {
        page.lines_outside_code()
            .filter(|line| line.starts_with(Self::LINT_ROW_START))
            .map(Self::level_of_row)
            .collect()
    }

    fn level_of_row(row: &str) -> (String, String) {
        let cells: Vec<&str> = row
            .split('|')
            .map(|cell| cell.trim().trim_matches('`'))
            .collect();
        let [_, _code, lint, level, ..] = cells[..] else {
            panic!("`{row}` holds no default level");
        };
        (lint.to_string(), level.to_string())
    }

    fn levels_of_prelude(text: &str) -> BTreeSet<(String, String)> {
        let mut sources = SourceMap::default();
        let source = sources.add(Self::PRELUDE, text);
        let forms = Reader::new(sources.file(source))
            .read()
            .expect("the lint module reads");
        forms.iter().filter_map(Self::level_of_entry).collect()
    }

    fn level_of_entry(form: &Form) -> Option<(String, String)> {
        let [head, lint, level, ..] = form.as_list()? else {
            return None;
        };
        let is_default = head.as_symbol()?.name() == Self::DEFAULT_ENTRY;
        let entry = (lint.as_symbol()?.name(), level.as_symbol()?.name());
        is_default.then(|| (entry.0.to_string(), entry.1.to_string()))
    }

    pub fn mismatches(&self) -> Vec<String> {
        let unstated = self.page.difference(&self.prelude).map(|(lint, level)| {
            format!(
                "{} gives `{lint}` the default `{level}`, which no entry of {} states",
                Self::PAGE,
                Self::PRELUDE
            )
        });
        let undocumented = self.prelude.difference(&self.page).map(|(lint, level)| {
            format!(
                "{} gives `{lint}` the default `{level}`, which no row of {} shows",
                Self::PRELUDE,
                Self::PAGE
            )
        });
        unstated.chain(undocumented).collect()
    }
}
