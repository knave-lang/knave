use std::fs;
use std::path::{Path, PathBuf};

use crate::failure::TaskFailure;
use crate::workspace::CargoWorkspace;

pub struct ShippedProfiles {
    workspace_manifest: PathBuf,
    crate_manifest: PathBuf,
}

impl ShippedProfiles {
    const MANIFEST: &'static str = "Cargo.toml";
    const TABLE_START: char = '[';
    const PROFILE_TABLE_START: &'static str = "[profile.";

    pub fn of(root: &Path) -> Result<Self, TaskFailure> {
        let crate_manifest = CargoWorkspace::read(root)?
            .manifests()
            .of_default_member()
            .ok_or_else(|| TaskFailure::compiler_missing(root))?;
        Ok(Self {
            workspace_manifest: root.join(Self::MANIFEST),
            crate_manifest: root.join(crate_manifest),
        })
    }

    pub fn write(&self) -> Result<(), TaskFailure> {
        let (profiles, _) = Self::split_profiles(&Self::read(&self.workspace_manifest)?);
        let (_, package) = Self::split_profiles(&Self::read(&self.crate_manifest)?);
        let shipped = format!("{}\n\n{profiles}", package.trim_end());
        fs::write(&self.crate_manifest, shipped)
            .map_err(|error| TaskFailure::unwritable(&self.crate_manifest, error))
    }

    fn read(path: &Path) -> Result<String, TaskFailure> {
        fs::read_to_string(path).map_err(|error| TaskFailure::unreadable(path, error))
    }

    fn split_profiles(manifest: &str) -> (String, String) {
        let mut is_in_profile = false;
        manifest.split_inclusive('\n').partition(|line| {
            if line.starts_with(Self::TABLE_START) {
                is_in_profile = line.starts_with(Self::PROFILE_TABLE_START);
            }
            is_in_profile
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::ExitCode;

    use super::ShippedProfiles;
    use crate::release::ShipProfilesTask;
    use crate::temporary_repository::TemporaryRepository;

    struct ProfiledWorkspace;

    impl ProfiledWorkspace {
        const WORKSPACE: &'static str = "[workspace]\nmembers = [\"crates/shapes\"]\n\n";
        const RELEASE: &'static str = "[profile.release]\nlto = \"fat\"\n\n";
        const METADATA: &'static str = "[workspace.metadata.shapes]\nsides = 4\n\n";
        const LOCAL: &'static str = "[profile.local]\ninherits = \"release\"\n";
        const CRATE: &'static str =
            "[package]\nname = \"shapes\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
        const CRATE_MANIFEST: &'static str = "crates/shapes/Cargo.toml";

        fn write(name: &str) -> TemporaryRepository {
            let workspace = TemporaryRepository::outside_git(name);
            let manifest = [Self::WORKSPACE, Self::RELEASE, Self::METADATA, Self::LOCAL];
            workspace.write("Cargo.toml", &manifest.concat());
            workspace.write(Self::CRATE_MANIFEST, Self::CRATE);
            workspace.write("crates/shapes/src/lib.rs", "");
            workspace
        }

        fn ship(workspace: &TemporaryRepository) -> String {
            ShippedProfiles::of(workspace.root())
                .and_then(|profiles| profiles.write())
                .expect("the profiles are written");
            fs::read_to_string(workspace.root().join(Self::CRATE_MANIFEST))
                .expect("the manifest reads")
        }

        fn shipped_manifest() -> String {
            format!("{}\n{}{}", Self::CRATE, Self::RELEASE, Self::LOCAL)
        }
    }

    #[test]
    fn the_crate_gains_each_profile_of_the_workspace_and_no_other_table() {
        let workspace = ProfiledWorkspace::write("shipped-profiles");
        assert_eq!(
            ProfiledWorkspace::ship(&workspace),
            ProfiledWorkspace::shipped_manifest()
        );
    }

    #[test]
    fn shipping_the_profiles_again_changes_nothing() {
        let workspace = ProfiledWorkspace::write("reshipped-profiles");
        ProfiledWorkspace::ship(&workspace);
        assert_eq!(
            ProfiledWorkspace::ship(&workspace),
            ProfiledWorkspace::shipped_manifest()
        );
    }

    #[test]
    fn the_task_succeeds_when_the_crate_carries_the_profiles() {
        let workspace = ProfiledWorkspace::write("shipped-profiles-task");
        assert_eq!(ShipProfilesTask.run(workspace.root()), ExitCode::SUCCESS);
    }

    #[test]
    fn the_task_fails_outside_a_workspace() {
        let folder = TemporaryRepository::outside_git("shipped-profiles-no-workspace");
        assert_eq!(ShipProfilesTask.run(folder.root()), ExitCode::FAILURE);
    }
}
