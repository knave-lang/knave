use std::path::PathBuf;

use crate::core::ModulePath;

#[derive(PartialEq, Eq, Hash)]
pub struct MissedModule {
    pub module: ModulePath,
    pub searched_root: PathBuf,
}
