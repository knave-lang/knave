use std::path::PathBuf;

use super::fetched_checkout::FetchedCheckout;
use super::walk_start::WalkStart;

use super::lender_arguments::LenderArguments;
use super::lent_tasks::LentTasks;
use crate::project::LibraryDependency;

#[derive(Clone, Debug)]
pub struct DirectLibrary {
    name: String,
    root: PathBuf,
    lent_tasks: LentTasks,
    fetched: Option<FetchedCheckout>,
}

impl DirectLibrary {
    pub fn of(library: &LibraryDependency, root: PathBuf, exported_tasks: Vec<String>) -> Self {
        Self {
            name: library.name.clone(),
            fetched: FetchedCheckout::of_library(library, &root),
            root,
            lent_tasks: LentTasks::new(exported_tasks),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn pinned_commit(&self) -> Option<&str> {
        self.fetched.as_ref().map(FetchedCheckout::pinned_commit)
    }

    pub fn walk_start(&self) -> WalkStart<'_> {
        WalkStart {
            root: &self.root,
            checkout: self
                .fetched
                .as_ref()
                .map(|fetched| fetched.bounds().clone()),
        }
    }

    pub fn lent_tasks(&self) -> &LentTasks {
        &self.lent_tasks
    }

    pub fn arguments(&self) -> LenderArguments<'_> {
        if self.fetched.is_some() {
            LenderArguments::fetched(&self.name, self.lent_tasks.names())
        } else {
            LenderArguments::local(&self.name, self.lent_tasks.names())
        }
    }
}
