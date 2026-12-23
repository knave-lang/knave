use crate::limit_approvals::LimitApprovals;

#[derive(Debug, PartialEq)]
enum Loosening {
    Changed { base: f64, head: f64 },
    Removed { base: f64 },
    WithoutBaseFile,
}

#[derive(Debug, PartialEq)]
pub struct LoosenedLimit {
    name: String,
    loosening: Loosening,
}

impl LoosenedLimit {
    pub fn changed(name: &str, base: f64, head: f64) -> Self {
        Self::new(name, Loosening::Changed { base, head })
    }

    pub fn removed(name: &str, base: f64) -> Self {
        Self::new(name, Loosening::Removed { base })
    }

    pub fn without_base_file(file: &str) -> Self {
        Self::new(file, Loosening::WithoutBaseFile)
    }

    fn new(name: &str, loosening: Loosening) -> Self {
        Self {
            name: name.to_string(),
            loosening,
        }
    }

    pub fn is_accepted_by(&self, approvals: &LimitApprovals) -> bool {
        approvals.accept(&self.name)
    }

    pub fn refusal(&self) -> String {
        format!(
            "{} {} Only the project owner may accept the change, with this trailer in a commit of the branch:\n    {}",
            self.name,
            self.reason(),
            LimitApprovals::trailer_line(&self.name)
        )
    }

    fn reason(&self) -> String {
        match self.loosening {
            Loosening::Changed { base, head } => {
                format!("is {head}, and was {base} at the base. Restore the limit.")
            }
            Loosening::Removed { base } => {
                format!("is gone, and was {base} at the base. Restore the limit.")
            }
            Loosening::WithoutBaseFile => {
                "holds limits but does not exist at the base, so no check can compare them. Keep the limits in the file that holds them at the base.".to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LoosenedLimit;

    #[test]
    fn a_refusal_names_both_values_and_the_trailer() {
        assert_eq!(
            LoosenedLimit::changed("MINIMUM_LINE_COVERAGE", 99.0, 98.5).refusal(),
            "MINIMUM_LINE_COVERAGE is 98.5, and was 99 at the base. Restore the limit. Only the project owner may accept the change, with this trailer in a commit of the branch:\n    Limit-Raised: MINIMUM_LINE_COVERAGE"
        );
    }

    #[test]
    fn a_refusal_says_that_a_limit_is_gone() {
        let refusal = LoosenedLimit::removed("MAXIMUM_CRAP", 8.0).refusal();
        assert!(
            refusal.starts_with("MAXIMUM_CRAP is gone, and was 8 at the base."),
            "{refusal}"
        );
    }
}
