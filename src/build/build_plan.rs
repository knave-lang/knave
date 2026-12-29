use std::ffi::OsStr;

use super::profile::BuildProfile;

pub struct BuildPlan {
    profile: BuildProfile,
}

impl BuildPlan {
    pub const EDITION: &str = "2024";
    const CAP_LINTS: [&str; 2] = ["--cap-lints", "allow"];
    const CARGO_RELEASE: [&str; 1] = ["--release"];
    const INCREMENTAL_IN_BUILD_DIRECTORY: [&str; 2] = ["-C", "incremental=incremental"];
    const INCREMENTAL_ON: &str = "1";
    const MANIFEST_PROFILE: &str = "[profile.dev]\ndebug = false\n";

    pub fn new(profile: BuildProfile) -> Self {
        Self { profile }
    }

    pub fn lint_flags(&self) -> &'static [&'static str] {
        &Self::CAP_LINTS
    }

    pub fn rustc_flags(&self) -> &'static [&'static str] {
        self.profile.rustc_arguments()
    }

    pub fn cargo_flags(&self) -> &'static [&'static str] {
        match self.profile {
            BuildProfile::Debug => &[],
            BuildProfile::Release => &Self::CARGO_RELEASE,
        }
    }

    pub fn cargo_profile_directory(&self) -> &'static str {
        self.profile.directory()
    }

    pub fn incremental_flags(&self, user_choice: Option<&OsStr>) -> &'static [&'static str] {
        let incremental = user_choice.map_or(self.profile.keeps_program_data_apart(), |choice| {
            choice == Self::INCREMENTAL_ON
        });
        if incremental {
            &Self::INCREMENTAL_IN_BUILD_DIRECTORY
        } else {
            &[]
        }
    }

    pub fn manifest_profile(&self) -> &'static str {
        Self::MANIFEST_PROFILE
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::{BuildPlan, BuildProfile};

    #[test]
    fn a_debug_build_is_incremental_by_default_and_a_release_build_is_not() {
        let debug = BuildPlan::new(BuildProfile::Debug);
        let release = BuildPlan::new(BuildProfile::Release);
        assert!(!debug.incremental_flags(None).is_empty());
        assert!(release.incremental_flags(None).is_empty());
    }

    #[test]
    fn a_profile_shares_program_data_only_when_cargo_can_choose_to_write_it() {
        for profile in [BuildProfile::Debug, BuildProfile::Release] {
            let plan = BuildPlan::new(profile);
            assert_eq!(
                BuildProfile::may_share_program_data(plan.cargo_profile_directory()),
                plan.incremental_flags(None).is_empty()
            );
        }
    }

    #[test]
    fn the_user_choice_of_incremental_compilation_wins() {
        let debug = BuildPlan::new(BuildProfile::Debug);
        let release = BuildPlan::new(BuildProfile::Release);
        assert!(debug.incremental_flags(Some(OsStr::new("0"))).is_empty());
        assert!(!release.incremental_flags(Some(OsStr::new("1"))).is_empty());
    }
}
