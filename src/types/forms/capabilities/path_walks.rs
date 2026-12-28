use crate::core::PathStep;
use crate::diagnostic::Diagnostic;
use crate::types::forms::{PlaceType, WalkedPath};

pub(in crate::types) trait PathWalks {
    fn walk_path<'e>(
        &mut self,
        steps: &'e [PathStep],
        base: PlaceType,
    ) -> Result<WalkedPath<'e>, Diagnostic>;
}
