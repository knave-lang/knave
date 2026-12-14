use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::cargo::Cargo;
use crate::failure::TaskFailure;
use crate::workspace_tests::WorkspaceTests;

pub struct CargoWorkspace {
    root: PathBuf,
    packages: Vec<MemberPackage>,
    tooling: Vec<MemberPackage>,
}

impl CargoWorkspace {
    const METADATA: [&'static str; 4] = ["metadata", "--format-version", "1", "--no-deps"];
    const MANIFEST_PATH_FLAG: &'static str = "--manifest-path";
    const MANIFEST: &'static str = "Cargo.toml";
    const TOOLING_PACKAGE: &'static str = env!("CARGO_PKG_NAME");

    pub fn read(root: &Path) -> Result<Self, TaskFailure> {
        let mut metadata = Cargo::command();
        metadata
            .args(Self::METADATA)
            .arg(Self::MANIFEST_PATH_FLAG)
            .arg(root.join(Self::MANIFEST));
        let stdout = Cargo::run(&mut metadata, |stderr| {
            TaskFailure::tool_failed("cargo metadata", stderr)
        })?;
        Self::parse(root, &String::from_utf8_lossy(&stdout))
    }

    pub fn package_names(&self) -> BTreeSet<String> {
        self.packages
            .iter()
            .map(|package| package.name.clone())
            .collect()
    }

    pub fn source_directories(&self) -> BTreeSet<PathBuf> {
        self.directories_of(&self.packages)
    }

    pub fn source_directories_with_tooling(&self) -> BTreeSet<PathBuf> {
        let mut directories = self.source_directories();
        directories.extend(self.directories_of(&self.tooling));
        directories
    }

    fn directories_of(&self, packages: &[MemberPackage]) -> BTreeSet<PathBuf> {
        Self::targets(packages)
            .filter_map(|target| target.source_file.parent())
            .map(|directory| self.root.join(directory))
            .collect()
    }

    pub fn tests(&self) -> Result<WorkspaceTests, TaskFailure> {
        let root_package = self
            .root_package_name()
            .ok_or_else(TaskFailure::metadata_malformed)?;
        let mut other_packages = self.member_names();
        other_packages.remove(&root_package);
        Ok(WorkspaceTests {
            root_package,
            other_packages,
            integration_tests: self.integration_test_names(),
        })
    }

    fn root_package_name(&self) -> Option<String> {
        self.packages
            .iter()
            .chain(&self.tooling)
            .find(|package| package.manifest == Path::new(Self::MANIFEST))
            .map(|package| package.name.clone())
    }

    fn member_names(&self) -> BTreeSet<String> {
        let mut names = self.package_names();
        names.extend(self.tooling.iter().map(|package| package.name.clone()));
        names
    }

    fn integration_test_names(&self) -> BTreeSet<String> {
        self.packages
            .iter()
            .chain(&self.tooling)
            .flat_map(|package| package.integration_tests.iter().cloned())
            .collect()
    }

    pub fn crate_names(&self) -> BTreeSet<String> {
        Self::targets(&self.packages)
            .map(|target| target.crate_name.clone())
            .collect()
    }

    fn targets(packages: &[MemberPackage]) -> impl Iterator<Item = &CrateTarget> {
        packages.iter().flat_map(|package| &package.targets)
    }

    fn parse(root: &Path, metadata: &str) -> Result<Self, TaskFailure> {
        let all_packages: Vec<MemberPackage> = serde_json::from_str(metadata)
            .ok()
            .and_then(|metadata| Self::member_packages(&metadata))
            .ok_or_else(TaskFailure::metadata_malformed)?;
        if let Some(package) = all_packages
            .iter()
            .find(|package| package.keeps_sources_at_root())
        {
            return Err(TaskFailure::sources_at_package_root(&package.name));
        }
        let (tooling, packages) = all_packages
            .into_iter()
            .partition(|package| package.name == Self::TOOLING_PACKAGE);
        Ok(Self {
            root: root.to_path_buf(),
            packages,
            tooling,
        })
    }

    fn member_packages(metadata: &Value) -> Option<Vec<MemberPackage>> {
        let workspace_root = WorkspaceRoot::new(metadata["workspace_root"].as_str()?);
        metadata["packages"]
            .as_array()?
            .iter()
            .map(|package| MemberPackage::read(package, &workspace_root))
            .collect()
    }
}

struct WorkspaceRoot<'a> {
    path: &'a Path,
}

impl<'a> WorkspaceRoot<'a> {
    fn new(path: &'a str) -> Self {
        Self {
            path: Path::new(path),
        }
    }

    fn within(&self, path: &str) -> PathBuf {
        let path = Path::new(path);
        path.strip_prefix(self.path).unwrap_or(path).to_path_buf()
    }
}

struct MemberPackage {
    name: String,
    manifest: PathBuf,
    targets: Vec<CrateTarget>,
    integration_tests: Vec<String>,
}

impl MemberPackage {
    fn read(package: &Value, workspace_root: &WorkspaceRoot) -> Option<Self> {
        let all_targets = package["targets"].as_array()?;
        let targets = all_targets
            .iter()
            .filter(|target| !CrateTarget::is_auxiliary(target))
            .map(|target| CrateTarget::read(target, workspace_root))
            .collect::<Option<Vec<_>>>()?;
        let integration_tests = all_targets
            .iter()
            .filter(|target| CrateTarget::is_integration_test(target))
            .map(|target| Some(target["name"].as_str()?.to_string()))
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            name: package["name"].as_str()?.to_string(),
            manifest: workspace_root.within(package["manifest_path"].as_str()?),
            targets,
            integration_tests,
        })
    }

    fn keeps_sources_at_root(&self) -> bool {
        let package_root = self.manifest.parent();
        self.targets
            .iter()
            .any(|target| target.source_file.parent() == package_root)
    }
}

struct CrateTarget {
    crate_name: String,
    source_file: PathBuf,
}

impl CrateTarget {
    const INTEGRATION_TEST_KIND: &'static str = "test";
    const AUXILIARY_KINDS: [&'static str; 4] = [
        Self::INTEGRATION_TEST_KIND,
        "bench",
        "example",
        "custom-build",
    ];

    fn is_auxiliary(target: &Value) -> bool {
        Self::kinds(target).any(|kind| Self::AUXILIARY_KINDS.contains(&kind))
    }

    fn is_integration_test(target: &Value) -> bool {
        Self::kinds(target).any(|kind| kind == Self::INTEGRATION_TEST_KIND)
    }

    fn kinds(target: &Value) -> impl Iterator<Item = &str> {
        target["kind"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    }

    fn read(target: &Value, workspace_root: &WorkspaceRoot) -> Option<Self> {
        Some(Self {
            crate_name: target["name"].as_str()?.replace('-', "_"),
            source_file: workspace_root.within(target["src_path"].as_str()?),
        })
    }
}

#[cfg(test)]
pub struct WorkspaceFixture;

#[cfg(test)]
impl WorkspaceFixture {
    const METADATA: &'static str = include_str!("../fixtures/workspace/metadata.json");
    const METADATA_WITHOUT_CRATES: &'static str =
        r#"{ "packages": [], "workspace_root": "/ledger" }"#;
    const DIRECTORY: &'static str = "fixtures/workspace";

    pub fn workspace() -> CargoWorkspace {
        Self::parsed(Self::METADATA)
    }

    pub fn without_crates() -> CargoWorkspace {
        Self::parsed(Self::METADATA_WITHOUT_CRATES)
    }

    pub fn this_repository() -> CargoWorkspace {
        CargoWorkspace::read(Self::repository_root()).expect("this repository's metadata reads")
    }

    pub fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(Self::DIRECTORY)
    }

    fn parsed(metadata: &str) -> CargoWorkspace {
        CargoWorkspace::parse(&Self::root(), metadata).expect("the fixture metadata parses")
    }

    fn metadata_without(owner: &str, field: &str) -> String {
        let mut metadata = Self::editable_metadata();
        metadata
            .pointer_mut(owner)
            .and_then(Value::as_object_mut)
            .and_then(|object| object.remove(field))
            .expect("the fixture metadata holds the field");
        metadata.to_string()
    }

    fn metadata_with(field: &str, text: &str) -> String {
        let mut metadata = Self::editable_metadata();
        *metadata
            .pointer_mut(field)
            .expect("the fixture metadata holds the field") = Value::from(text);
        metadata.to_string()
    }

    fn editable_metadata() -> Value {
        serde_json::from_str(Self::METADATA).expect("the fixture metadata is JSON")
    }

    pub fn repository_root() -> &'static Path {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        manifest.parent().unwrap_or(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_source_directory_of_each_crate_but_not_of_its_tooling() {
        let root = WorkspaceFixture::root();
        assert_eq!(
            WorkspaceFixture::workspace().source_directories(),
            BTreeSet::from([root.join("src"), root.join("syntax/src")])
        );
    }

    #[test]
    fn adds_the_tooling_sources_on_request() {
        let root = WorkspaceFixture::root();
        assert_eq!(
            WorkspaceFixture::workspace().source_directories_with_tooling(),
            BTreeSet::from([
                root.join("src"),
                root.join("syntax/src"),
                root.join("xtask/src")
            ])
        );
    }

    #[test]
    fn names_each_package_but_not_its_tooling() {
        assert_eq!(
            WorkspaceFixture::workspace().package_names(),
            BTreeSet::from(["ledger-lang".to_string(), "ledger-syntax".to_string()])
        );
    }

    #[test]
    fn names_each_crate_as_its_symbols_do_but_not_its_tooling() {
        assert_eq!(
            WorkspaceFixture::workspace().crate_names(),
            BTreeSet::from(["ledger_lang".to_string(), "ledger_syntax".to_string()])
        );
    }

    #[test]
    fn splits_the_tests_between_the_root_package_and_every_other_member() {
        let tests = WorkspaceFixture::workspace().tests().unwrap();
        assert_eq!(tests.root_package, "ledger-lang");
        assert_eq!(
            tests.other_packages,
            BTreeSet::from(["ledger-syntax", "xtask"].map(String::from))
        );
    }

    #[test]
    fn names_the_package_whose_manifest_sits_at_the_workspace_root() {
        assert_eq!(
            WorkspaceFixture::workspace().root_package_name(),
            Some("ledger-lang".to_string())
        );
    }

    #[test]
    fn names_each_member_with_its_tooling() {
        assert_eq!(
            WorkspaceFixture::workspace().member_names(),
            BTreeSet::from(["ledger-lang", "ledger-syntax", "xtask"].map(String::from))
        );
    }

    #[test]
    fn names_each_integration_test_but_no_other_auxiliary_target() {
        assert_eq!(
            WorkspaceFixture::workspace().integration_test_names(),
            BTreeSet::from(["cli".to_string()])
        );
    }

    #[test]
    fn reads_the_crates_of_this_repository_without_its_tooling() {
        let directories = WorkspaceFixture::this_repository().source_directories();
        let tooling = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        assert!(!directories.is_empty());
        assert!(!directories.contains(&tooling));
    }

    #[test]
    fn rejects_metadata_that_lacks_a_field() {
        const WORKSPACE: &str = "";
        const MEMBER: &str = "/packages/1";
        const MEMBER_TARGET: &str = "/packages/1/targets/0";
        for (owner, field) in [
            (WORKSPACE, "workspace_root"),
            (WORKSPACE, "packages"),
            (MEMBER, "name"),
            (MEMBER, "manifest_path"),
            (MEMBER, "targets"),
            (MEMBER_TARGET, "name"),
            (MEMBER_TARGET, "src_path"),
        ] {
            let metadata = WorkspaceFixture::metadata_without(owner, field);
            let failure = CargoWorkspace::parse(&WorkspaceFixture::root(), &metadata).err();
            assert!(
                failure.is_some_and(|failure| failure.to_string().contains("`cargo metadata`")),
                "metadata without `{owner}/{field}` parsed"
            );
        }
    }

    #[test]
    fn refuses_a_crate_whose_sources_sit_at_its_package_root() {
        for (source_file, path, package) in [
            (
                "/packages/1/targets/0/src_path",
                "/ledger/syntax/lib.rs",
                "ledger-syntax",
            ),
            (
                "/packages/2/targets/1/src_path",
                "/ledger/main.rs",
                "ledger-lang",
            ),
        ] {
            let metadata = WorkspaceFixture::metadata_with(source_file, path);
            let failure = CargoWorkspace::parse(&WorkspaceFixture::root(), &metadata).err();
            assert!(
                failure.is_some_and(|failure| failure.to_string().contains(&format!(
                    "the package `{package}` keeps a crate's source file at its root"
                ))),
                "a source file at `{path}` was accepted"
            );
        }
    }

    #[test]
    fn reports_a_directory_without_a_manifest() {
        let failure = CargoWorkspace::read(&WorkspaceFixture::root()).err();
        assert!(
            failure
                .unwrap()
                .to_string()
                .contains("`cargo metadata` failed")
        );
    }
}
