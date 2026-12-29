#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildProfile {
    Debug,
    Release,
}

impl BuildProfile {
    const ALL: [Self; 2] = [Self::Debug, Self::Release];
    const OPTIMIZE: [&'static str; 2] = ["-C", "opt-level=3"];

    pub fn rustc_arguments(self) -> &'static [&'static str] {
        match self {
            BuildProfile::Debug => &[],
            BuildProfile::Release => &Self::OPTIMIZE,
        }
    }

    pub fn directory(self) -> &'static str {
        match self {
            BuildProfile::Debug => "debug",
            BuildProfile::Release => "release",
        }
    }

    pub fn may_share_program_data(directory: &str) -> bool {
        !Self::ALL
            .into_iter()
            .any(|profile| profile.directory() == directory && profile.keeps_program_data_apart())
    }

    pub fn keeps_program_data_apart(self) -> bool {
        self == BuildProfile::Debug
    }
}
