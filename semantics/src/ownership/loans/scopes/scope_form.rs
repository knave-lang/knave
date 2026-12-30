use crate::ownership::loans::loan_rules::LoanRules;
use crate::types::TypedBlock;

pub enum ScopeForm<'f> {
    Statement,
    Operand,
    Binding,
    Block(EnteredBlock<'f>),
    Turns,
    Unlifted,
    BlockOfArguments,
}

pub struct EnteredBlock<'f> {
    pub block: &'f TypedBlock,
    pub gives_a_borrow: bool,
}

impl<'f> ScopeForm<'f> {
    pub fn of_block(block: &'f TypedBlock, rules: &LoanRules<'_>) -> Self {
        let gives_a_borrow =
            (block.tail()).is_some_and(|tail| rules.borrow_holding_types().include(&tail.ty));
        Self::Block(EnteredBlock {
            block,
            gives_a_borrow,
        })
    }
}
