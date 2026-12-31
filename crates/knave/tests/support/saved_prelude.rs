use std::path::PathBuf;

use knave::expand::PreludeState;
use knave::run::MacroInterpreter;

use super::{Fixture, FixtureReports, SharedOutcomes};

pub struct SavedPreludeAgreement {
    paths: Vec<PathBuf>,
    outcomes: &'static SharedOutcomes,
}

impl SavedPreludeAgreement {
    pub fn of(paths: Vec<PathBuf>, outcomes: &'static SharedOutcomes) -> Self {
        Self { paths, outcomes }
    }

    pub fn assert_loaded_prelude_agrees(&self) {
        let saved: &'static [u8] = PreludeState::build(&MacroInterpreter).save().leak();
        let outcomes = self.outcomes;
        let built =
            FixtureReports::compute(self.paths.clone(), move |path| outcomes.stage_report(path));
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
