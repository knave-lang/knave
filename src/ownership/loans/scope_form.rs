use super::loan_rules::LoanRules;
use crate::types::TypedBlock;

pub enum ScopeForm<'f> {
    Statement,
    Operand,
    Binding,
    Block {
        block: &'f TypedBlock,
        gives_a_borrow: bool,
    },
    Turns,
    Unlifted,
    BoundArguments,
    MovedArguments,
}

impl<'f> ScopeForm<'f> {
    pub fn of_block(block: &'f TypedBlock, rules: &LoanRules<'_>) -> Self {
        let gives_a_borrow =
            (block.tail()).is_some_and(|tail| rules.borrow_holding_types().include(&tail.ty));
        Self::Block {
            block,
            gives_a_borrow,
        }
    }
}
