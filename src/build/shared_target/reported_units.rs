use std::collections::BTreeSet;
use std::path::PathBuf;

pub struct ReportedUnits {
    pub hashed: BTreeSet<String>,
    pub unhashed_packages: BTreeSet<String>,
    pub path_packages: BTreeSet<String>,
    pub built: Option<PathBuf>,
}
