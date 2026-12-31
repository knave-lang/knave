use std::path::PathBuf;

use crate::workspace::CargoWorkspace;

pub enum CompilerVariant {
    Plain,
    CountingPackage,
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

    pub fn with_counters(checkout: &CargoWorkspace) -> Self {
        checkout
            .manifests()
            .named(Self::COUNTING_PACKAGE)
            .map_or(Self::CountersFeature, |_| Self::CountingPackage)
    }

    pub fn cargo_arguments(&self) -> &'static [&'static str] {
        match self {
            Self::Plain => &[],
            Self::CountingPackage => &Self::COUNTING_PACKAGE_SELECTION,
            Self::CountersFeature => &Self::COUNTERS_FEATURE_SELECTION,
        }
    }

    pub fn manifest(&self, checkout: &CargoWorkspace) -> Option<PathBuf> {
        match self {
            Self::CountingPackage => checkout.manifests().named(Self::COUNTING_PACKAGE),
            Self::Plain | Self::CountersFeature => checkout.manifests().of_default_member(),
        }
    }

    pub fn cleans_first(&self) -> bool {
        match self {
            Self::Plain => true,
            Self::CountingPackage | Self::CountersFeature => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::WorkspaceFixture;

    #[test]
    fn this_repository_counts_with_its_counting_package() {
        let checkout = WorkspaceFixture::this_repository();
        assert_eq!(
            CompilerVariant::with_counters(&checkout).manifest(&checkout),
            Some(PathBuf::from("crates/counting-compiler/Cargo.toml"))
        );
    }

    #[test]
    fn a_checkout_without_the_counting_package_counts_with_the_default_package() {
        let checkout = WorkspaceFixture::workspace();
        assert_eq!(
            CompilerVariant::with_counters(&checkout).manifest(&checkout),
            Some(PathBuf::from("Cargo.toml"))
        );
    }
}
