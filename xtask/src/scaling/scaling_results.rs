use super::failure::ScalingFailure;
use super::known_slowdown::KnownSlowdown;
use super::scaled_program::ScaledProgram;
use super::subject_growth::SubjectGrowth;
use super::verdict::ScalingVerdict;
use crate::bench::MarkdownTable;
use crate::failure::TaskFailure;

pub struct ScalingResults {
    growths: Vec<SubjectGrowth>,
    quadratic_by_design: Vec<SubjectGrowth>,
}

impl ScalingResults {
    const TABLE_HEADER: [&'static str; 6] = ["Program", "Count", "N", "2N", "4N", "Exponent"];

    pub fn new(growths: Vec<SubjectGrowth>, quadratic_by_design: Vec<SubjectGrowth>) -> Self {
        Self {
            growths,
            quadratic_by_design,
        }
    }

    pub fn table(&self) -> String {
        let mut table = MarkdownTable::new(&Self::TABLE_HEADER);
        self.growths
            .iter()
            .chain(&self.quadratic_by_design)
            .for_each(|subject| table.push(subject.cells()));
        table.to_string()
    }

    pub fn check(&self, known: &[KnownSlowdown]) -> Result<String, TaskFailure> {
        self.require_quadratic_growth_seen()?;
        ScalingVerdict::new(&self.growths, known).check()
    }

    fn require_quadratic_growth_seen(&self) -> Result<(), TaskFailure> {
        match ScalingVerdict::new(&self.quadratic_by_design, &[]).check() {
            Ok(_) => Err(ScalingFailure::QuadraticGrowthMissed {
                program: ScaledProgram::QUADRATIC.name(),
            }
            .into()),
            Err(_) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scaling::growth::Growth;

    struct ResultsFixture;

    impl ResultsFixture {
        fn with_linear_control() -> ScalingResults {
            let control = ScaledProgram::QUADRATIC.name();
            let linear = SubjectGrowth::new(control, "emit", Growth::new([100, 200, 400]));
            ScalingResults::new(Vec::new(), vec![linear])
        }
    }

    #[test]
    fn fails_when_the_quadratic_program_looks_linear() {
        let failure = ResultsFixture::with_linear_control()
            .check(&[])
            .unwrap_err()
            .to_string();
        assert!(failure.contains("cannot see a slowdown"), "{failure}");
    }
}
