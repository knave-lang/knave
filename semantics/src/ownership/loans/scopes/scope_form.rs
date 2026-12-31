use crate::types::TypedBlock;

pub enum ScopeForm<'f> {
    Statement,
    Operand,
    Binding,
    Block(&'f TypedBlock),
    Turns,
    Unlifted,
    BlockOfArguments,
}
