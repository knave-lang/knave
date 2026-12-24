use super::crate_fingerprint::CrateFingerprint;
use crate::build::target_crate_name::TargetCrateName;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnhashedCrate {
    package: String,
    crate_name: TargetCrateName,
}

impl UnhashedCrate {
    pub fn new(package: &str, target: &str) -> Self {
        Self {
            package: package.to_string(),
            crate_name: TargetCrateName::of(target),
        }
    }

    pub fn package(&self) -> &str {
        &self.package
    }

    pub fn is_compiled_by(&self, fingerprint: &CrateFingerprint) -> bool {
        fingerprint.package() == self.package
            && fingerprint.crate_names().contains(&self.crate_name)
    }
}
