use super::evaluated_paths::EvaluatedPaths;
use super::region::Region;
use super::region_form::{Exit, RegionForm};

pub(super) struct RegionStack<'t> {
    regions: Vec<Region<'t>>,
    paths: EvaluatedPaths,
    paths_out_of_the_text: EvaluatedPaths,
}

impl<'t> RegionStack<'t> {
    pub fn new() -> Self {
        Self {
            regions: Vec::new(),
            paths: EvaluatedPaths::at_the_start(),
            paths_out_of_the_text: EvaluatedPaths::NoneArrive,
        }
    }

    pub fn paths(&mut self) -> &mut EvaluatedPaths {
        &mut self.paths
    }

    pub fn start(&mut self, mut region: Region<'t>) {
        region.paths.enter(&self.paths);
        self.regions.push(region);
    }

    pub fn last(&mut self) -> Option<(&mut Region<'t>, &mut EvaluatedPaths)> {
        let region = self.regions.last_mut()?;
        Some((region, &mut self.paths))
    }

    pub fn innermost(&self, matches: impl Fn(&Region<'t>) -> bool) -> Option<usize> {
        self.regions.iter().rposition(matches)
    }

    pub fn end_last(&mut self) -> Option<RegionForm> {
        let region = self.regions.pop()?;
        let last = std::mem::take(&mut self.paths);
        match region.form {
            RegionForm::Exit(Exit::EndOf(target)) => self.end_early(target, last),
            RegionForm::Exit(Exit::NextRound) => {}
            RegionForm::Exit(Exit::OutsideTheText) => {
                let paths_out = std::mem::take(&mut self.paths_out_of_the_text);
                self.paths_out_of_the_text = paths_out.joined_with(last);
            }
            form => self.paths = region.paths.after(form, last),
        }
        Some(region.form)
    }

    pub fn into_paths(mut self) -> EvaluatedPaths {
        while self.end_last().is_some() {}
        self.paths.joined_with(self.paths_out_of_the_text)
    }

    fn end_early(&mut self, target: usize, paths: EvaluatedPaths) {
        if let Some(region) = self.regions.get_mut(target) {
            region.paths.end(paths);
        }
    }
}
