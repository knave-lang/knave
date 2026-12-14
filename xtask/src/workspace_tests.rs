use std::collections::BTreeSet;

pub struct WorkspaceTests {
    pub root_package: String,
    pub other_packages: BTreeSet<String>,
    pub integration_tests: BTreeSet<String>,
}
