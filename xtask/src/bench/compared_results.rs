use std::path::PathBuf;

use clap::Args;

use super::accepted_programs::AcceptedPrograms;
use super::comparison::Comparison;
use super::counter_gate::CounterGate;
use super::growth_gate::GrowthGate;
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
        help = "A program whose rise a trailer of the pull request accepts"
    )]
    accepted: Vec<String>,
}

impl ComparedResults {
    pub fn compare(&self, length: ReportLength) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        let accepted = self.accepted_programs();
        Ok(length.render(&Comparison::new(&baseline, &candidate, &accepted)))
    }

    pub fn check_counters(&self) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        CounterGate::new(&baseline, &candidate).check(&self.accepted_programs())
    }

    pub fn check_instructions(&self) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        InstructionGate::new(&baseline, &candidate).check(&self.accepted_programs())
    }

    pub fn accepted_programs(&self) -> AcceptedPrograms {
        AcceptedPrograms::new(self.accepted.iter().cloned())
    }

    fn load(&self) -> Result<[ResultSet; 2], TaskFailure> {
        Ok([
            ResultSet::load(&self.baseline)?,
            ResultSet::load(&self.candidate)?,
        ])
    }
}
