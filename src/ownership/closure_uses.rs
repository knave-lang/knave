use rustc_hash::FxHashSet;

use crate::core::BindingId;

pub(super) struct ClosurePass {
    pub(super) passed: BindingId,
    pub(super) target: Option<BindingId>,
}

#[derive(Default)]
pub(super) struct ClosureUses {
    pub(super) used: FxHashSet<BindingId>,
    pub(super) called: FxHashSet<BindingId>,
    pub(super) passes: Vec<ClosurePass>,
    pub(super) callers: FxHashSet<BindingId>,
}

impl ClosureUses {
    pub(super) fn carried_among(
        &self,
        parameters: impl Iterator<Item = BindingId>,
    ) -> FxHashSet<BindingId> {
        let mut carried: FxHashSet<BindingId> = parameters
            .filter(|parameter| self.used.contains(parameter) && !self.called.contains(parameter))
            .collect();
        while let Some(passed) = self.passed_out_of(&carried) {
            carried.remove(&passed);
        }
        carried
    }

    fn passed_out_of(&self, carried: &FxHashSet<BindingId>) -> Option<BindingId> {
        (self.passes.iter())
            .find(|pass| {
                carried.contains(&pass.passed)
                    && pass.target.is_none_or(|target| !carried.contains(&target))
            })
            .map(|pass| pass.passed)
    }
}
