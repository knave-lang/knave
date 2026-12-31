use crate::emit::fragment::{Code, Fragment, Grouping};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::emit) struct OwnerBlock;

impl OwnerBlock {
    pub fn written_by(callee: &TypedExpr, code: Code) -> Code {
        if Self::is_called_by(callee) {
            Self::around(code)
        } else {
            code
        }
    }

    pub fn is_called_by(callee: &TypedExpr) -> bool {
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(leaf)) if leaf.is_owner_block())
    }

    pub fn around(code: Code) -> Code {
        Code {
            fragments: vec![Fragment::Grouped(Grouping::OwnerBlock, code.fragments)],
            ..code
        }
    }
}
