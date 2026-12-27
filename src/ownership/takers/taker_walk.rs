use std::ptr;

use crate::ownership::kept_passes::KeptPasses;
use crate::types::TypedLambda;

pub(in crate::ownership) struct TakerWalk<'e> {
    root: &'e TypedLambda,
    kept_passes: KeptPasses<'e>,
}

impl<'e> TakerWalk<'e> {
    pub(in crate::ownership) fn new(root: &'e TypedLambda, kept_passes: KeptPasses<'e>) -> Self {
        Self { root, kept_passes }
    }

    pub(in crate::ownership) fn root(&self) -> &'e TypedLambda {
        self.root
    }

    pub(in crate::ownership) fn kept_passes(&self) -> KeptPasses<'e> {
        self.kept_passes
    }

    pub(in crate::ownership) fn settles(&self, lambda: &TypedLambda) -> bool {
        self.settles_nested_takers() || ptr::eq(self.root, lambda)
    }

    pub(in crate::ownership) fn settles_nested_takers(&self) -> bool {
        !self.kept_passes.follow_callers()
    }
}
