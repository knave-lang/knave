use super::accepted_programs::AcceptedPrograms;
use super::growth_policy::GrowthPolicy;
use super::rise::Rise;
use crate::failure::TaskFailure;

pub trait GrowthGate<'a> {
    fn policy(&self) -> &'static GrowthPolicy;

    fn compared(&self) -> Vec<Rise<'a>>;

    fn rises(&self) -> Vec<Rise<'a>> {
        self.policy().rises_among(self.compared())
    }

    fn verdict(&self, accepted: &AcceptedPrograms) -> Result<String, TaskFailure> {
        self.policy().verdict(self.rises(), accepted)
    }
}
