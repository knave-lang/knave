use super::program_work::ProgramWork;
use crate::failure::TaskFailure;

pub struct WorkRatio;

impl WorkRatio {
    pub fn summed_over(works: &[ProgramWork]) -> Result<f64, TaskFailure> {
        if works.is_empty() {
            return Err(Self::failure(
                "the interpreter refused every compute-bound program",
            ));
        }
        let interpreted: f64 = works.iter().map(|work| work.interpreted_milliseconds).sum();
        let compiled: f64 = works.iter().map(|work| work.compiled_milliseconds).sum();
        match compiled > 0.0 {
            true => Ok(interpreted / compiled),
            false => Err(Self::failure(
                "the compiled programs did no work to compare with",
            )),
        }
    }

    fn failure(message: &str) -> TaskFailure {
        TaskFailure::new(message.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct WorkFixture;

    impl WorkFixture {
        fn ratio(milliseconds: &[(f64, f64)]) -> Result<f64, String> {
            let works: Vec<ProgramWork> = milliseconds
                .iter()
                .map(|(interpreted, compiled)| ProgramWork {
                    interpreted_milliseconds: *interpreted,
                    compiled_milliseconds: *compiled,
                })
                .collect();
            WorkRatio::summed_over(&works).map_err(|failure| failure.to_string())
        }
    }

    #[test]
    fn sums_the_work_before_it_divides() {
        let ratio = WorkFixture::ratio(&[(700.0, 2.0), (3_300.0, 18.0)]);
        assert_eq!(ratio, Ok(200.0));
    }

    #[test]
    fn needs_a_program_that_the_interpreter_runs() {
        let failure = WorkFixture::ratio(&[]).unwrap_err();
        assert!(failure.contains("refused every"), "{failure}");
    }

    #[test]
    fn needs_compiled_work_to_compare_with() {
        let failure = WorkFixture::ratio(&[(700.0, 0.0)]).unwrap_err();
        assert!(failure.contains("did no work"), "{failure}");
    }
}
