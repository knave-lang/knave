use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::lent_locals::LentLocals;
use crate::core::BindingId;
use crate::types::{
    TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedProgram,
};

pub struct KeptLocals<'b> {
    program: &'b TypedProgram,
    block: &'b TypedBlock,
    lent: OnceCell<FxHashSet<BindingId>>,
}

impl<'b> KeptLocals<'b> {
    pub fn of(program: &'b TypedProgram, value: &'b TypedExpr) -> Option<Self> {
        let TypedExprKind::Control(TypedControl::Block(block)) = &value.kind else {
            return None;
        };
        program.type_holds_borrow(&value.ty).then(|| Self {
            program,
            block,
            lent: OnceCell::new(),
        })
    }

    pub fn block(&self) -> &'b TypedBlock {
        self.block
    }

    pub fn outlive_the_block(&self, local: BindingId) -> bool {
        self.is_kept_by_a_block_inside(local) || self.lent().contains(&local)
    }

    fn is_kept_by_a_block_inside(&self, local: BindingId) -> bool {
        let own = self.block.items.iter().filter_map(TypedBodyItem::as_let);
        own.into_iter().all(|(binder, _)| binder.binding != local)
    }

    fn lent(&self) -> &FxHashSet<BindingId> {
        self.lent
            .get_or_init(|| LentLocals::of(self.program, self.block))
    }
}
