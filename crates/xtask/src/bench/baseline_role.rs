use super::growth_finding::GrowthFinding;
use super::growth_policy::GrowthPolicy;
use super::method_description::MethodDescription;
use super::missing_subject::MissingSubject;

#[derive(Clone, Copy)]
pub enum BaselineRole {
    Gated,
    Informational,
}

impl BaselineRole {
    const NO_ACCEPTED_COUNTERS: &'static str =
        "The accepted baseline has no counters, so no counter is compared with it.\n";

    pub fn missing_counters(self, missing: &[MissingSubject]) -> String {
        match self {
            Self::Gated => Self::list(
                "The check fails",
                missing.iter().map(MissingSubject::to_string),
            ),
            Self::Informational => Self::list(
                "The comparison is incomplete",
                missing.iter().map(MissingSubject::describe),
            ),
        }
    }

    fn list(heading: &str, items: impl Iterator<Item = String>) -> String {
        let list: String = items.map(|item| format!("- {item}\n")).collect();
        format!("{heading}:\n\n{list}")
    }

    pub fn no_counters(self, unchecked_reason: &'static str) -> &'static str {
        match self {
            Self::Gated => unchecked_reason,
            Self::Informational => Self::NO_ACCEPTED_COUNTERS,
        }
    }

    pub fn explanation(self) -> String {
        match self {
            Self::Gated => format!("\n{}\n\n{}", Self::criterion(), MethodDescription),
            Self::Informational => String::new(),
        }
    }

    fn criterion() -> String {
        format!(
            "A stage rises when its instruction count grows by more than {}. The check \
             compares each stage with the base branch's counts, not with the accepted \
             baseline, and fails on a rise, a missing stage or an unmeasured program unless \
             an `{}` trailer names the program.",
            GrowthPolicy::INSTRUCTIONS.tolerance(),
            GrowthPolicy::INSTRUCTIONS.trailer()
        )
    }
}
