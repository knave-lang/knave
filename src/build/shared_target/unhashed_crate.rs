use super::crate_fingerprint::CrateFingerprint;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnhashedCrate {
    package: String,
    crate_name: String,
}

impl UnhashedCrate {
    pub fn new(package: &str, target: &str) -> Self {
        Self {
            package: package.to_string(),
            crate_name: target.replace('-', "_"),
        }
    }

    pub fn package(&self) -> &str {
        &self.package
    }

    pub fn is_compiled_by(&self, fingerprint: &CrateFingerprint) -> bool {
        fingerprint.package() == self.package && fingerprint.compiles(&self.crate_name)
    }
}
