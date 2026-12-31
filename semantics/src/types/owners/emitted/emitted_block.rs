use crate::types::{TypedBlock, TypedBodyItem, TypedExprKind, TypedLeaf};

pub struct EmittedBlock<'b> {
    block: &'b TypedBlock,
}

impl<'b> EmittedBlock<'b> {
    pub fn of(block: &'b TypedBlock) -> Self {
        Self { block }
    }

    pub fn depth(&self) -> usize {
        usize::from(!self.only_names_its_value())
    }

    fn only_names_its_value(&self) -> bool {
        matches!(
            self.block.items.as_slice(),
            [_, TypedBodyItem::Expr(last)] if matches!(last.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
        )
    }
}
