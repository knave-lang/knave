use std::path::{Path, PathBuf};

use crate::workspace::CargoWorkspace;

pub enum CompilerVariant {
    Plain,
    CountingPackage { manifest: PathBuf },
    CountersFeature,
}

impl CompilerVariant {
    const COUNTING_PACKAGE: &'static str = "counting-compiler";
    const COUNTERS_FEATURE: &'static str = "counters";
    const COUNTING_PACKAGE_SELECTION: [&'static str; 4] = [
        "--package",
        Self::COUNTING_PACKAGE,
        "--features",
        Self::COUNTERS_FEATURE,
    ];
    const COUNTERS_FEATURE_SELECTION: [&'static str; 2] = ["--features", Self::COUNTERS_FEATURE];
    const ROOT_MANIFEST: &'static str = "Cargo.toml";

    pub fn with_counters(checkout: &CargoWorkspace) -> Self {
        checkout
            .manifest_of(Self::COUNTING_PACKAGE)
            .map_or(Self::CountersFeature, |manifest| Self::CountingPackage {
                manifest,
            })
    }

    pub fn cargo_arguments(&self) -> &'static [&'static str] {
        match self {
            Self::Plain => &[],
            Self::CountingPackage { .. } => &Self::COUNTING_PACKAGE_SELECTION,
            Self::CountersFeature => &Self::COUNTERS_FEATURE_SELECTION,
        }
    }

    pub fn manifest(&self) -> &Path {
        match self {
            Self::CountingPackage { manifest } => manifest,
            Self::Plain | Self::CountersFeature => Path::new(Self::ROOT_MANIFEST),
        }
    }

    pub fn cleans_first(&self) -> bool {
        match self {
            Self::Plain => true,
            Self::CountingPackage { .. } | Self::CountersFeature => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::WorkspaceFixture;

    #[test]
    fn this_repository_counts_with_its_counting_package() {
        let variant = CompilerVariant::with_counters(&WorkspaceFixture::this_repository());
        assert_eq!(
            variant.manifest(),
            Path::new("xtask/counting-compiler/Cargo.toml")
        );
    }

    #[test]
    fn a_checkout_without_the_counting_package_counts_with_the_root_package() {
        let variant = CompilerVariant::with_counters(&WorkspaceFixture::workspace());
        assert_eq!(variant.manifest(), Path::new("Cargo.toml"));
    }
}
