mod crate_version;
mod package_files;
mod release_notes;
mod release_version;
mod shipped_profiles;
mod toml_text;
mod version_bump;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;

use crate::failure::TaskFailure;
use crate_version::CrateVersion;
use release_notes::ReleaseNotes;
use release_version::ReleaseVersion;
use shipped_profiles::ShippedProfiles;
use version_bump::VersionBump;

#[derive(Args)]
pub struct NextReleaseTask {
    #[arg(help = "The latest release tag, such as v0.1.0")]
    latest: String,
    #[arg(help = "The labels of the pull requests that the release ships")]
    labels: Vec<String>,
}

impl NextReleaseTask {
    pub fn run(self) -> ExitCode {
        match self.next_tag() {
            Ok(tag) => {
                println!("{tag}");
                ExitCode::SUCCESS
            }
            Err(failure) => failure.report(),
        }
    }

    fn next_tag(&self) -> Result<String, TaskFailure> {
        let bump = VersionBump::from_labels(self.labels.iter().map(String::as_str));
        Ok(ReleaseVersion::parse_tag(&self.latest)?.bumped(bump).tag())
    }
}

#[derive(Args)]
pub struct SetVersionTask {
    #[arg(help = "The version to write into the crate, such as 0.1.1")]
    version: String,
    #[arg(
        long,
        help = "The checkout whose version to write [default: this workspace]"
    )]
    workspace: Option<PathBuf>,
}

impl SetVersionTask {
    pub fn run(self, root: &Path) -> ExitCode {
        match self.write(root) {
            Ok(()) => ExitCode::SUCCESS,
            Err(failure) => failure.report(),
        }
    }

    fn write(&self, root: &Path) -> Result<(), TaskFailure> {
        let version = ReleaseVersion::parse(&self.version)?;
        let workspace = self.workspace.as_deref().unwrap_or(root);
        CrateVersion::new(workspace).set(&version)
    }
}

#[derive(Args)]
pub struct ShipProfilesTask;

impl ShipProfilesTask {
    pub fn run(self, root: &Path) -> ExitCode {
        match ShippedProfiles::of(root).and_then(|profiles| profiles.write()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(failure) => failure.report(),
        }
    }
}

#[derive(Args)]
pub struct ReleaseNotesTask {
    #[arg(
        help = "A JSON list of the pull requests that the release ships, each with a number, a title and labels"
    )]
    pulls: PathBuf,
}

impl ReleaseNotesTask {
    pub fn run(self) -> ExitCode {
        match self.notes() {
            Ok(notes) => {
                print!("{notes}");
                ExitCode::SUCCESS
            }
            Err(failure) => failure.report(),
        }
    }

    fn notes(&self) -> Result<String, TaskFailure> {
        let json = fs::read_to_string(&self.pulls)
            .map_err(|error| TaskFailure::unreadable(&self.pulls, error))?;
        Ok(ReleaseNotes::parse(&json)?.render())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{NextReleaseTask, SetVersionTask};
    use crate::temporary_repository::TemporaryRepository;

    struct SetVersionFixture;

    impl SetVersionFixture {
        const FILES: [(&'static str, &'static str, &'static str); 2] = [
            (
                "Cargo.toml",
                include_str!("../../fixtures/release/manifest.toml"),
                include_str!("../../fixtures/release/versioned-manifest.toml"),
            ),
            (
                "Cargo.lock",
                include_str!("../../fixtures/release/lock.toml"),
                include_str!("../../fixtures/release/versioned-lock.toml"),
            ),
        ];

        fn unversioned_checkout(name: &str) -> TemporaryRepository {
            let checkout = TemporaryRepository::outside_git(name);
            for (file, unversioned, _) in Self::FILES {
                checkout.write(file, unversioned);
            }
            checkout
        }

        fn is_versioned(checkout: &Path) -> bool {
            Self::FILES.iter().all(|(file, _, versioned)| {
                fs::read_to_string(checkout.join(file)).is_ok_and(|text| text == *versioned)
            })
        }
    }

    #[test]
    fn the_version_goes_into_the_named_workspace_alone() {
        let root = SetVersionFixture::unversioned_checkout("set-version-root");
        let named = SetVersionFixture::unversioned_checkout("set-version-named");
        let task = SetVersionTask {
            version: "0.1.1".to_string(),
            workspace: Some(named.root().to_path_buf()),
        };

        assert!(task.write(root.root()).is_ok());

        assert!(SetVersionFixture::is_versioned(named.root()));
        assert!(!SetVersionFixture::is_versioned(root.root()));
    }

    #[test]
    fn the_version_goes_into_this_workspace_when_none_is_named() {
        let root = SetVersionFixture::unversioned_checkout("set-version-default");
        let task = SetVersionTask {
            version: "0.1.1".to_string(),
            workspace: None,
        };

        assert!(task.write(root.root()).is_ok());

        assert!(SetVersionFixture::is_versioned(root.root()));
    }

    struct NextReleaseFixture;

    impl NextReleaseFixture {
        const LATEST: &'static str = "v0.1.0";

        fn next(latest: &str, labels: &[&str]) -> Result<String, String> {
            let release = NextReleaseTask {
                latest: latest.to_string(),
                labels: labels.iter().map(ToString::to_string).collect(),
            };
            release.next_tag().map_err(|failure| failure.to_string())
        }
    }

    #[test]
    fn no_label_releases_the_next_patch() {
        assert_eq!(
            NextReleaseFixture::next(NextReleaseFixture::LATEST, &[]),
            Ok("v0.1.1".to_string())
        );
    }

    #[test]
    fn the_minor_label_releases_the_next_minor() {
        assert_eq!(
            NextReleaseFixture::next(NextReleaseFixture::LATEST, &["release:minor"]),
            Ok("v0.2.0".to_string())
        );
    }

    #[test]
    fn the_major_label_releases_the_next_major() {
        assert_eq!(
            NextReleaseFixture::next(NextReleaseFixture::LATEST, &["release:major"]),
            Ok("v1.0.0".to_string())
        );
    }

    #[test]
    fn a_malformed_tag_is_refused() {
        assert!(NextReleaseFixture::next("release-1", &[]).is_err());
    }
}
