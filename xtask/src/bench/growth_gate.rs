use super::accepted_programs::AcceptedPrograms;
use super::growth_change::GrowthChange;
use super::growth_policy::GrowthPolicy;
use crate::failure::TaskFailure;

pub trait GrowthGate<'a> {
    fn policy(&self) -> &'static GrowthPolicy;

    fn changes(&self) -> Vec<GrowthChange<'a>>;

    fn rises(&self) -> Vec<GrowthChange<'a>> {
        self.policy().rises_among(self.changes())
    }

    fn verdict(&self, accepted: &AcceptedPrograms) -> Result<String, TaskFailure> {
        self.policy().verdict(self.rises(), accepted)
    }
}
