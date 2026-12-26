use super::evaluated_paths::EvaluatedPaths;
use super::region_form::RegionForm;

#[derive(Default)]
pub(super) struct RegionPaths {
    entry: EvaluatedPaths,
    ended: EvaluatedPaths,
}

impl RegionPaths {
    pub fn enter(&mut self, paths: &EvaluatedPaths) {
        self.entry = paths.clone();
    }

    pub fn end(&mut self, paths: EvaluatedPaths) {
        self.ended = std::mem::take(&mut self.ended).joined_with(paths);
    }

    pub fn end_at_the_entry(&mut self) {
        self.end(self.entry.clone());
    }

    pub fn restart(&mut self, paths: &mut EvaluatedPaths) {
        self.end(std::mem::replace(paths, self.entry.clone()));
    }

    pub fn after(self, form: RegionForm, last: EvaluatedPaths) -> EvaluatedPaths {
        match form {
            RegionForm::Group | RegionForm::ArmBlock | RegionForm::LastBranch | RegionForm::Arm => {
                self.ended.joined_with(last)
            }
            RegionForm::Branch => self.ended.joined_with(last).joined_with(self.entry),
            RegionForm::Loop | RegionForm::Pattern => self.ended,
            RegionForm::Macro {
                arguments_left: 1..,
            }
            | RegionForm::Head(_) => last,
            RegionForm::Leaving => EvaluatedPaths::NoneArrive,
            _ => self.entry,
        }
    }
}
