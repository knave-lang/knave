use crate::support::heavy_run::{Narrowing, Selection, TestArguments};

pub struct ExactName {
    arguments: TestArguments,
}

impl ExactName {
    pub fn from_process() -> Self {
        Self::of(TestArguments::from_process())
    }

    pub fn of(arguments: TestArguments) -> Self {
        Self { arguments }
    }
}

impl Narrowing for ExactName {
    fn narrows(&self) -> bool {
        let Selection { filters, exact } = self.arguments.selection();
        exact && !filters.is_empty()
    }
}
