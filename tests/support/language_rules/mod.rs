mod guide_page;
mod page_link;

use std::path::{Path, PathBuf};

use knave::cli::ReferencePages;

use page_link::PageLink;

pub use guide_page::GuidePage;

pub struct LanguageRules {
    index: GuidePage,
    files: Vec<GuidePage>,
    reference: Vec<GuidePage>,
}

impl LanguageRules {
    pub const INDEX: &str = "docs/language.md";
    const FOLDER: &str = "docs/language";
    const ROW_START: &str = "| [";

    pub fn written() -> Self {
        Self::new(
            GuidePage::read(Path::new(Self::INDEX)),
            GuidePage::all_in(Self::FOLDER),
            GuidePage::all_in(ReferencePages::FOLDER),
        )
    }

    pub fn new(index: GuidePage, files: Vec<GuidePage>, reference: Vec<GuidePage>) -> Self {
        Self {
            index,
            files,
            reference,
        }
    }

    pub fn files_without_one_row(&self) -> Vec<String> {
        let rows = self.rows();
        self.files
            .iter()
            .map(|file| (file, Self::rows_of(file, &rows)))
            .filter(|(_, count)| *count != 1)
            .map(|(file, count)| {
                format!(
                    "{} has {count} rows for `{}`: give each file one row",
                    Self::INDEX,
                    file.path().display()
                )
            })
            .collect()
    }

    fn rows_of(file: &GuidePage, rows: &[PathBuf]) -> usize {
        rows.iter().filter(|row| *row == file.path()).count()
    }

    pub fn rows_without_a_file(&self) -> Vec<String> {
        self.rows()
            .iter()
            .filter(|row| !self.files.iter().any(|file| file.path() == *row))
            .map(|row| {
                format!(
                    "{} has a row for `{}`, which is no file of {}",
                    Self::INDEX,
                    row.display(),
                    Self::FOLDER
                )
            })
            .collect()
    }

    fn rows(&self) -> Vec<PathBuf> {
        self.index
            .lines()
            .filter(|line| line.starts_with(Self::ROW_START))
            .filter_map(|row| PageLink::all_in(row).next())
            .map(|link| link.path_from(self.index.path()))
            .collect()
    }

    pub fn broken_links(&self) -> Vec<String> {
        self.rule_pages()
            .flat_map(|page| self.broken_links_of(page))
            .collect()
    }

    fn broken_links_of(&self, page: &GuidePage) -> Vec<String> {
        page.links()
            .filter(|link| self.is_broken(link, page))
            .map(|link| {
                format!(
                    "{} links to `{}`, which names no page or heading",
                    page.path().display(),
                    link.target()
                )
            })
            .collect()
    }

    fn is_broken(&self, link: &PageLink, from: &GuidePage) -> bool {
        let path = link.path_from(from.path());
        let mut pages = self.rule_pages().chain(&self.reference);
        match pages.find(|page| page.path() == path) {
            Some(page) => !page.resolves(link),
            None => Self::belongs_to_the_guides(&path),
        }
    }

    fn belongs_to_the_guides(path: &Path) -> bool {
        path.starts_with(Self::FOLDER) || path.starts_with(ReferencePages::FOLDER)
    }

    fn rule_pages(&self) -> impl Iterator<Item = &GuidePage> {
        std::iter::once(&self.index).chain(&self.files)
    }
}
