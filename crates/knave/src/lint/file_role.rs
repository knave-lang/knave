#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileRole {
    LibraryRoot,
    Test,
    Other,
}
