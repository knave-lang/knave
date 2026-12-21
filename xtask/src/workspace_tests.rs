use std::collections::BTreeSet;

pub struct WorkspaceTests {
    pub root_package: String,
    pub members: BTreeSet<String>,
    pub integration_tests: BTreeSet<String>,
}

impl WorkspaceTests {
    pub fn members_beside_the_root(&self) -> BTreeSet<String> {
        let mut members = self.members.clone();
        members.remove(&self.root_package);
        members
    }
}
