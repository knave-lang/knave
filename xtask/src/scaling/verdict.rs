use std::fmt::Display;

use super::growth::Growth;
use super::known_slowdown::KnownSlowdown;
use super::subject_growth::SubjectGrowth;
use crate::failure::TaskFailure;

pub struct ScalingVerdict<'a> {
    slowdowns: Vec<&'a SubjectGrowth>,
    known: &'a [KnownSlowdown],
}

impl<'a> ScalingVerdict<'a> {
    pub fn new(growths: &'a [SubjectGrowth], known: &'a [KnownSlowdown]) -> Self {
        let slowdowns = growths
            .iter()
            .filter(|subject| subject.reaches_limit())
            .collect();
        Self { slowdowns, known }
    }

    pub fn check(&self) -> Result<String, TaskFailure> {
        let problems: Vec<String> = [self.new_slowdowns(), self.stale_entries()]
            .into_iter()
            .flatten()
            .collect();
        match problems.is_empty() {
            true => Ok(self.pass_line()),
            false => Err(TaskFailure::new(problems.join("\n\n"))),
        }
    }

    fn new_slowdowns(&self) -> Option<String> {
        let unknown = self
            .slowdowns
            .iter()
            .filter(|slowdown| !self.known.iter().any(|known| known.covers(slowdown)));
        Self::listed(
            format!(
                "These counts reach the growth exponent {}, and `KnownSlowdown::ALL` does not \
                 list them. Only the project owner approves a new entry:",
                Growth::MAXIMUM_GROWTH_EXPONENT
            ),
            unknown,
        )
    }

    fn stale_entries(&self) -> Option<String> {
        let stale = self
            .known
            .iter()
            .filter(|known| !self.slowdowns.iter().any(|slowdown| known.covers(slowdown)));
        Self::listed(
            format!(
                "These counts no longer reach the growth exponent {}. Remove their entries from \
                 `KnownSlowdown::ALL`:",
                Growth::MAXIMUM_GROWTH_EXPONENT
            ),
            stale,
        )
    }

    fn listed(heading: String, items: impl Iterator<Item = impl Display>) -> Option<String> {
        let list: String = items.map(|item| format!("\n- {item}")).collect();
        (!list.is_empty()).then(|| format!("{heading}{list}"))
    }

    fn pass_line(&self) -> String {
        format!(
            "No count reaches the growth exponent {} except the {} known slowdowns.\n",
            Growth::MAXIMUM_GROWTH_EXPONENT,
            self.known.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scaling::values_by_size::ValuesBySize;

    struct VerdictFixture;

    impl VerdictFixture {
        const LINEAR: ValuesBySize<u64> = [100, 200, 400];
        const QUADRATIC: ValuesBySize<u64> = [100, 400, 1_600];
        const KNOWN: [KnownSlowdown; 1] = [KnownSlowdown::new("orders", "emit", "rm-0000")];

        fn check(emit: ValuesBySize<u64>, known: &[KnownSlowdown]) -> Result<String, String> {
            let growths = [
                Self::growth("check", Self::LINEAR),
                Self::growth("emit", emit),
            ];
            ScalingVerdict::new(&growths, known)
                .check()
                .map_err(|failure| failure.to_string())
        }

        fn growth(subject: &str, counts: ValuesBySize<u64>) -> SubjectGrowth {
            SubjectGrowth::new("orders", subject, Growth::new(counts))
        }
    }

    #[test]
    fn linear_growth_passes() {
        assert_eq!(
            VerdictFixture::check(VerdictFixture::LINEAR, &[]).unwrap(),
            "No count reaches the growth exponent 1.2 except the 0 known slowdowns.\n"
        );
    }

    #[test]
    fn an_unlisted_slowdown_fails_by_name() {
        let failure = VerdictFixture::check(VerdictFixture::QUADRATIC, &[]).unwrap_err();
        assert_eq!(
            failure,
            "These counts reach the growth exponent 1.2, and `KnownSlowdown::ALL` does not list \
             them. Only the project owner approves a new entry:\n\
             - `orders` `emit`: 100 to 400 to 1,600 (exponent 2.00)"
        );
    }

    #[test]
    fn a_listed_slowdown_passes() {
        let checked = VerdictFixture::check(VerdictFixture::QUADRATIC, &VerdictFixture::KNOWN);
        assert!(checked.is_ok(), "{checked:?}");
    }

    #[test]
    fn a_listed_count_under_the_limit_fails_until_its_entry_goes() {
        let failure =
            VerdictFixture::check(VerdictFixture::LINEAR, &VerdictFixture::KNOWN).unwrap_err();
        assert_eq!(
            failure,
            "These counts no longer reach the growth exponent 1.2. Remove their entries from \
             `KnownSlowdown::ALL`:\n- `orders` `emit`, which rm-0000 fixes"
        );
    }

    #[test]
    fn an_entry_covers_neither_another_stage_nor_another_program() {
        for (program, subject) in [("orders", "check"), ("invoices", "emit")] {
            let known = [KnownSlowdown::new(program, subject, "rm-0000")];
            let failure = VerdictFixture::check(VerdictFixture::QUADRATIC, &known).unwrap_err();
            assert!(failure.contains("- `orders` `emit`: "), "{failure}");
            assert!(failure.contains("Remove their entries"), "{failure}");
        }
    }
}
