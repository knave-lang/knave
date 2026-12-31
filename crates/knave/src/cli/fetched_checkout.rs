use std::path::Path;

use super::checkout_bounds::CheckoutBounds;
use crate::project::LibraryDependency;

#[derive(Clone, Debug)]
pub struct FetchedCheckout {
    bounds: CheckoutBounds,
    pinned_commit: String,
}

impl FetchedCheckout {
    pub fn of_library(library: &LibraryDependency, root: &Path) -> Option<Self> {
        let pinned_commit = library.source.pinned_commit()?;
        Some(Self {
            bounds: CheckoutBounds::of(root),
            pinned_commit: pinned_commit.to_string(),
        })
    }

    pub fn bounds(&self) -> &CheckoutBounds {
        &self.bounds
    }

    pub fn pinned_commit(&self) -> &str {
        &self.pinned_commit
    }
}
