use std::path::PathBuf;

use knave::expand::PreludeState;

use super::{Fixture, FixtureReports, SharedOutcomes};

pub struct SavedPreludeAgreement {
    paths: Vec<PathBuf>,
}

impl SavedPreludeAgreement {
    pub fn of(paths: Vec<PathBuf>) -> Self {
        Self { paths }
    }

    pub fn assert_loaded_prelude_agrees(&self) {
        let saved: &'static [u8] = PreludeState::build().save().leak();
        let built = FixtureReports::compute(self.paths.clone(), |path| {
            SharedOutcomes::of_process().stage_report(path)
        });
        let loaded = FixtureReports::compute(self.paths.clone(), move |path| {
            let prelude = PreludeState::load(saved).expect("the saved prelude loads");
            Fixture::load(path)
                .with_saved_prelude(prelude)
                .stage_outcome()
                .report()
                .to_string()
        });
        for path in &self.paths {
            assert_eq!(
                loaded.report(path),
                built.report(path),
                "a loaded prelude changes {}",
                path.display()
            );
        }
    }
}
