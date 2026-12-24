use crate::limit_approvals::LimitApprovals;

#[derive(Debug, PartialEq)]
enum Loosening {
    Changed { base: f64, head: f64 },
    Removed { base: f64 },
    Repeated { base: f64, head: Vec<f64> },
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

    pub fn repeated(name: &str, base: f64, head: &[f64]) -> Self {
        let head = head.to_vec();
        Self::new(name, Loosening::Repeated { base, head })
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
        match &self.loosening {
            Loosening::Changed { base, head } => {
                format!("is {head}, and was {base} at the base. Restore the limit.")
            }
            Loosening::Removed { base } => {
                format!("is gone, and was {base} at the base. Restore the limit.")
            }
            Loosening::Repeated { base, head } => format!(
                "is defined {} times, as {}, and was {base} at the base. Define the limit once.",
                head.len(),
                Self::listed(head)
            ),
        }
    }

    fn listed(values: &[f64]) -> String {
        let values: Vec<String> = values.iter().map(f64::to_string).collect();
        values.join(" and ")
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

    #[test]
    fn a_refusal_lists_each_value_of_a_limit_defined_twice() {
        let refusal = LoosenedLimit::repeated("MAXIMUM_CRAP", 8.0, &[8.0, 9.5]).refusal();
        assert!(
            refusal.starts_with(
                "MAXIMUM_CRAP is defined 2 times, as 8 and 9.5, and was 8 at the base. Define the limit once."
            ),
            "{refusal}"
        );
    }
}
