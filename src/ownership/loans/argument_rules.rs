use super::copied_out_of::CopiedOutOf;
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use crate::types::TypedExpr;

pub trait ArgumentRules {
    fn lent(&self, value: &TypedExpr, held: Holdings, changes: &mut LayerChanges<'_>) -> Holdings;

    fn moved(&self, value: &TypedExpr, held: Holdings, changes: &mut LayerChanges<'_>) -> Holdings;

    fn collapsed(
        &self,
        references: usize,
        held: Holdings,
        changes: &mut LayerChanges<'_>,
    ) -> Holdings;

    fn copied_out_of(
        &self,
        _copied: CopiedOutOf,
        held: Holdings,
        _changes: &mut LayerChanges<'_>,
    ) -> Holdings {
        held
    }
}
