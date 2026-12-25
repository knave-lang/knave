use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use crate::ownership::kept_borrows::CopiedReferences;
use crate::types::TypedExpr;

pub trait ArgumentRules {
    fn copied_references(&self) -> CopiedReferences {
        CopiedReferences::LoseTheirLoans
    }

    fn lent(&self, value: &TypedExpr, held: Holdings, changes: &mut LayerChanges<'_>) -> Holdings;

    fn moved(&self, value: &TypedExpr, held: Holdings, changes: &mut LayerChanges<'_>) -> Holdings;

    fn collapsed(
        &self,
        references: usize,
        held: Holdings,
        changes: &mut LayerChanges<'_>,
    ) -> Holdings;
}
