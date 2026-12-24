use std::fs;
use std::path::{Path, PathBuf};

use knave::format::MarkdownFence;

use super::page_link::PageLink;

pub struct GuidePage {
    path: PathBuf,
    text: String,
}

impl GuidePage {
    const HEADING_START: char = '#';
    const ANCHOR_SEPARATOR: char = '-';
    const ANCHOR_PUNCTUATION: &str = " -_";

    pub fn all_in(folder: &str) -> Vec<Self> {
        let mut paths: Vec<PathBuf> = fs::read_dir(folder)
            .expect("the guide folder is readable")
            .map(|entry| entry.expect("a guide entry is readable").path())
            .collect();
        paths.sort();
        paths.iter().map(|path| Self::read(path)).collect()
    }

    pub fn read(path: &Path) -> Self {
        let text = fs::read_to_string(path).expect("a guide page is readable");
        Self::new(path, &text)
    }

    pub fn new(path: impl AsRef<Path>, text: &str) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            text: text.to_string(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn links(&self) -> impl Iterator<Item = PageLink<'_>> {
        self.lines_outside_code().flat_map(PageLink::all_in)
    }

    pub fn has_anchor_of(&self, link: &PageLink) -> bool {
        link.anchor()
            .is_none_or(|anchor| self.has_heading_anchor(anchor))
    }

    fn has_heading_anchor(&self, anchor: &str) -> bool {
        self.lines_outside_code()
            .filter_map(|line| line.strip_prefix(Self::HEADING_START))
            .map(|heading| Self::anchor_of(heading.trim_start_matches(Self::HEADING_START)))
            .any(|heading_anchor| heading_anchor == anchor)
    }

    pub fn lines_outside_code(&self) -> impl Iterator<Item = &str> {
        MarkdownFence::lines_outside(&self.text)
    }

    fn anchor_of(heading: &str) -> String {
        heading
            .trim()
            .to_lowercase()
            .chars()
            .filter(|character| {
                character.is_alphanumeric() || Self::ANCHOR_PUNCTUATION.contains(*character)
            })
            .map(|character| match character {
                ' ' => Self::ANCHOR_SEPARATOR,
                kept => kept,
            })
            .collect()
    }
}
