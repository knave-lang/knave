use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputKey {
    Named { profile: String, name: String },
    Path(PathBuf),
}

impl OutputKey {
    pub fn named(profile: &str, name: &str) -> Self {
        Self::Named {
            profile: profile.to_string(),
            name: name.to_string(),
        }
    }
}
