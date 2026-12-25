use std::collections::BTreeSet;

pub struct MainBodyName {
    taken: BTreeSet<String>,
}

impl MainBodyName {
    const PREFERRED: &'static str = "main_body";

    pub fn beside(taken: BTreeSet<String>) -> Self {
        Self { taken }
    }

    pub fn unused(&self) -> String {
        let mut name = Self::PREFERRED.to_string();
        while self.taken.contains(&name) {
            name.push('_');
        }
        name
    }
}
