use super::copy_key::CopyKey;
use super::copy_plan::CopyPlan;
use super::planned_copy::PlannedCopy;
use crate::core::BindingId;

pub(super) struct CopyFamilies<'p> {
    plan: &'p CopyPlan,
}

impl<'p> CopyFamilies<'p> {
    pub(super) fn new(plan: &'p CopyPlan) -> Self {
        Self { plan }
    }

    pub(super) fn of(&self, readers: &[BindingId]) -> Vec<Vec<CopyKey>> {
        let mut families: Vec<Vec<CopyKey>> = Vec::new();
        let copies = readers
            .iter()
            .flat_map(|reader| self.plan.copies().of(*reader));
        for key in copies.map(PlannedCopy::key) {
            let (calling, others): (Vec<_>, Vec<_>) =
                (families.into_iter()).partition(|family| self.calls(family, key));
            families = others;
            let members = calling.into_iter().flatten().chain([key.clone()]);
            families.push(members.collect());
        }
        families
    }

    pub(super) fn calls(&self, family: &[CopyKey], called: &CopyKey) -> bool {
        (family.iter()).any(|member| self.plan.sites().calls(member, called))
    }
}
