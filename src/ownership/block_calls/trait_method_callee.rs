use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct TraitMethodCallee;

impl TraitMethodCallee {
    pub fn method(program: &TypedProgram, callee: &TypedExpr) -> Option<BindingId> {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = callee.kind else {
            return None;
        };
        let methods = program.declarations.traits().methods();
        methods.get(&binding).map(|_| binding)
    }
}
