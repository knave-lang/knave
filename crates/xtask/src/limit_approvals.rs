use std::collections::BTreeSet;

use crate::failure::TaskFailure;
use crate::git::Git;

pub struct LimitApprovals {
    names: BTreeSet<String>,
}

impl LimitApprovals {
    pub const TRAILER: &str = "Limit-Raised";

    pub fn since(git: &Git, base: &str) -> Result<Self, TaskFailure> {
        Ok(Self::parse(&git.trailers_since(Self::TRAILER, base)?))
    }

    pub fn parse(trailers: &str) -> Self {
        Self {
            names: trailers.split_whitespace().map(String::from).collect(),
        }
    }

    pub fn trailer_line(name: &str) -> String {
        format!("{}: {name}", Self::TRAILER)
    }

    pub fn accept(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

#[cfg(test)]
mod tests {
    use super::LimitApprovals;

    #[test]
    fn each_trailer_accepts_every_limit_it_names_and_no_other() {
        let approvals = LimitApprovals::parse("MAXIMUM_CRAP\n\nMAXIMUM_LINES MINIMUM_COVERAGE\n");
        for name in ["MAXIMUM_CRAP", "MAXIMUM_LINES", "MINIMUM_COVERAGE"] {
            assert!(approvals.accept(name), "{name}");
        }
        assert!(!approvals.accept("MAXIMUM"));
    }

    #[test]
    fn the_trailer_line_names_the_limit() {
        assert_eq!(
            LimitApprovals::trailer_line("MAXIMUM_CRAP"),
            "Limit-Raised: MAXIMUM_CRAP"
        );
    }
}
