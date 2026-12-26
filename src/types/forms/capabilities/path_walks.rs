use crate::core::PathStep;
use crate::diagnostic::Diagnostic;
use crate::types::forms::{PlaceType, WalkedPath};

pub(in crate::types) trait PathWalks {
    fn walk_path(&mut self, steps: &[PathStep], base: PlaceType) -> Result<WalkedPath, Diagnostic>;
}
