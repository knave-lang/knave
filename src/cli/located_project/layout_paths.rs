use std::path::Path;

pub struct LayoutPaths<'p> {
    pub entry: &'p Path,
    pub library_root: &'p Path,
}

impl LayoutPaths<'_> {
    pub fn entry_help(&self) -> String {
        format!("write `{}` with a `main` function", self.entry.display())
    }
}
