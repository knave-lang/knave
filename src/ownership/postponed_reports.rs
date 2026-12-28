use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Default)]
pub struct PostponedReports {
    pub until_confirmed: Diagnostics,
    pub until_kinds_are_emitted: Diagnostics,
}

impl PostponedReports {
    pub(super) fn extend(&mut self, until_confirmed: impl IntoIterator<Item = Diagnostic>) {
        self.until_confirmed
            .extend(until_confirmed.into_iter().collect());
    }

    pub(super) fn distinct(self) -> Self {
        Self {
            until_confirmed: self.until_confirmed.distinct(),
            until_kinds_are_emitted: self.until_kinds_are_emitted.distinct(),
        }
    }
}

impl From<Diagnostics> for PostponedReports {
    fn from(until_confirmed: Diagnostics) -> Self {
        Self {
            until_confirmed,
            ..Self::default()
        }
    }
}
