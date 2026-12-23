use super::copy_key::CopyKey;
use super::copy_plan::CopyPlan;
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
        for key in copies.map(|copy| &copy.key) {
            let (related, others): (Vec<_>, Vec<_>) = (families.into_iter())
                .partition(|family| family.iter().any(|member| self.are_related(member, key)));
            families = others;
            let members = related.into_iter().flatten().chain([key.clone()]);
            families.push(members.collect());
        }
        families
    }

    fn are_related(&self, left: &CopyKey, right: &CopyKey) -> bool {
        self.plan.sites().calls(left, right) || self.plan.sites().calls(right, left)
    }
}
