use std::path::{Component, Path, PathBuf};

pub struct PageLink<'p> {
    target: &'p str,
    file: &'p str,
    anchor: Option<&'p str>,
}

impl<'p> PageLink<'p> {
    const START: &'static str = "](";
    const END: char = ')';
    const ANCHOR_START: char = '#';
    const FOLDER_END: char = '/';
    const PAGE_EXTENSION: &'static str = ".md";
    const SCHEME_END: &'static str = "://";

    pub fn all_in(text: &'p str) -> impl Iterator<Item = Self> {
        text.split(Self::START)
            .skip(1)
            .filter_map(|rest| rest.split(Self::END).next())
            .map(Self::parse)
            .filter(Self::names_a_page)
    }

    fn parse(target: &'p str) -> Self {
        let (file, anchor) = match target.split_once(Self::ANCHOR_START) {
            Some((file, anchor)) => (file, Some(anchor)),
            None => (target, None),
        };
        Self {
            target,
            file,
            anchor,
        }
    }

    fn names_a_page(&self) -> bool {
        let is_local = !self.file.contains(Self::SCHEME_END);
        let is_written_as_a_path =
            self.file.contains(Self::FOLDER_END) || self.file.ends_with(Self::PAGE_EXTENSION);
        is_local && (self.anchor.is_some() || is_written_as_a_path)
    }

    pub fn target(&self) -> &'p str {
        self.target
    }

    pub fn anchor(&self) -> Option<&'p str> {
        self.anchor
    }

    pub fn path_from(&self, page: &Path) -> PathBuf {
        if self.file.is_empty() {
            return page.to_path_buf();
        }
        let folder = page.parent().unwrap_or(Path::new(""));
        Self::without_parent_steps(&folder.join(self.file))
    }

    fn without_parent_steps(path: &Path) -> PathBuf {
        let mut resolved = PathBuf::new();
        for component in path.components() {
            let has_a_folder_to_leave = resolved.file_name().is_some();
            if component == Component::ParentDir && has_a_folder_to_leave {
                resolved.pop();
            } else {
                resolved.push(component);
            }
        }
        resolved
    }
}
