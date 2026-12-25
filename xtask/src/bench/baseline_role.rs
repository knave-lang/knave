use super::counter_gate::CounterGate;
use super::growth_finding::GrowthFinding;
use super::growth_policy::GrowthPolicy;
use super::growth_policy::growth_gate::GrowthGate;
use super::measurement::Measurement;
use super::missing_subject::MissingSubject;

#[derive(Clone, Copy)]
pub enum BaselineRole {
    Gated,
    Informational,
}

impl BaselineRole {
    const NO_ACCEPTED_COUNTERS: &'static str =
        "The accepted baseline has no counters, so no counter is compared with it.\n";

    pub fn notes<'a>(self, gate: &impl GrowthGate<'a>) -> Vec<String> {
        match self {
            Self::Gated => gate.notes(),
            Self::Informational => gate.descriptions(),
        }
    }

    pub fn missing_counter(self, missing: &MissingSubject) -> String {
        match self {
            Self::Gated => format!("The check fails: {missing}.\n"),
            Self::Informational => {
                format!("The comparison is incomplete. {}.\n", missing.describe())
            }
        }
    }

    pub fn no_counters(self) -> &'static str {
        match self {
            Self::Gated => CounterGate::NO_BASELINE_COUNTERS,
            Self::Informational => Self::NO_ACCEPTED_COUNTERS,
        }
    }

    pub fn explanation(self) -> String {
        match self {
            Self::Gated => format!("\n{}\n\n{}", Self::criterion(), Measurement::method()),
            Self::Informational => String::new(),
        }
    }

    fn criterion() -> String {
        format!(
            "A stage rises when its instruction count grows by more than {}. The check \
             compares each stage with the base branch's counts, not with the accepted \
             baseline, and fails on a rise unless an `{}` trailer names its program.",
            GrowthPolicy::INSTRUCTIONS.tolerance(),
            GrowthPolicy::INSTRUCTIONS.trailer()
        )
    }
}
