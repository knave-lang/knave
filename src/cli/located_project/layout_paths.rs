use std::path::Path;

pub struct LayoutPaths<'p> {
    pub entry: &'p Path,
    pub library_root: &'p Path,
}
