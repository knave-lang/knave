use std::path::PathBuf;

use clap::Args;

use super::accepted_programs::AcceptedPrograms;
use super::comparison::Comparison;
use super::counter_gate::CounterGate;
use super::growth_gate::GrowthGate;
use super::growth_policy::GrowthPolicy;
use super::instruction_gate::InstructionGate;
use super::report_length::ReportLength;
use super::results::ResultSet;
use crate::failure::TaskFailure;

#[derive(Args)]
pub struct ComparedResults {
    baseline: PathBuf,
    candidate: PathBuf,
    #[arg(
        long,
        action = clap::ArgAction::Append,
        help = "A program whose counter rise a `Counters-Accepted:` trailer of the pull request accepts"
    )]
    counters_accepted: Vec<String>,
    #[arg(
        long,
        action = clap::ArgAction::Append,
        help = "A program whose instruction rise an `Instructions-Accepted:` trailer of the pull request accepts"
    )]
    instructions_accepted: Vec<String>,
}

impl ComparedResults {
    pub fn compare(&self, length: ReportLength) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        let counters = self.counters_accepted();
        let instructions = self.instructions_accepted();
        let comparison = Comparison::new([&baseline, &candidate], &counters, &instructions);
        Ok(length.render(&comparison))
    }

    pub fn check_counters(&self) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        CounterGate::new(&baseline, &candidate, &self.counters_accepted()).check()
    }

    pub fn check_instructions(&self) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        InstructionGate::new(&baseline, &candidate, &self.instructions_accepted()).check()
    }

    pub fn counters_accepted(&self) -> AcceptedPrograms {
        AcceptedPrograms::new(&GrowthPolicy::COUNTERS, self.counters_accepted.clone())
    }

    pub fn instructions_accepted(&self) -> AcceptedPrograms {
        AcceptedPrograms::new(
            &GrowthPolicy::INSTRUCTIONS,
            self.instructions_accepted.clone(),
        )
    }

    fn load(&self) -> Result<[ResultSet; 2], TaskFailure> {
        Ok([
            ResultSet::load(&self.baseline)?,
            ResultSet::load(&self.candidate)?,
        ])
    }
}
