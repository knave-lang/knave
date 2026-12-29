use super::growth::Growth;
use super::known_slowdown::KnownSlowdown;
use super::subject_growth::SubjectGrowth;
use crate::failure::TaskFailure;
use crate::known_problems::{KnownProblemsVerdict, VerdictWording};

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

    pub fn check(self) -> Result<String, TaskFailure> {
        let wording = self.wording();
        KnownProblemsVerdict::new(self.slowdowns, self.known, wording).check()
    }

    fn wording(&self) -> VerdictWording {
        let limit = Growth::MAXIMUM_GROWTH_EXPONENT;
        VerdictWording {
            new_problems: format!(
                "These counts reach the growth exponent {limit}, and `KnownSlowdown::ALL` does not \
                 list them. Only the project owner approves a new entry:"
            ),
            stale_entries: format!(
                "These counts no longer reach the growth exponent {limit}. Remove their entries \
                 from `KnownSlowdown::ALL`:"
            ),
            pass_line: format!(
                "No count reaches the growth exponent {limit} except the {} known slowdowns.\n",
                self.known.len()
            ),
        }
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
