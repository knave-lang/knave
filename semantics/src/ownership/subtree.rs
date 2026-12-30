use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{ChildVisit, TypedExpr, TypedExprKind, TypedLeaf};

pub struct Subtree;

impl Subtree {
    pub fn of(root: &TypedExpr) -> Vec<&TypedExpr> {
        let mut expressions = vec![root];
        let mut next = 0;
        while let Some(expr) = expressions.get(next).copied() {
            ChildVisit::of(expr).each(&mut |child| expressions.push(child));
            next += 1;
        }
        expressions
    }

    pub fn reached<'e>(
        root: &'e TypedExpr,
        children: impl Fn(&'e TypedExpr) -> Vec<&'e TypedExpr>,
    ) -> Vec<&'e TypedExpr> {
        let mut expressions = vec![root];
        let mut next = 0;
        while let Some(expr) = expressions.get(next).copied() {
            expressions.extend(children(expr));
            next += 1;
        }
        expressions
    }

    pub fn first_capture(closure: &TypedExpr) -> Option<BindingId> {
        Self::outer_locals(&Self::of(closure)).next()
    }

    pub fn outer_locals<'l>(expressions: &'l [&TypedExpr]) -> impl Iterator<Item = BindingId> + 'l {
        let bound: FxHashSet<BindingId> = expressions
            .iter()
            .flat_map(|expr| expr.binders())
            .map(|binder| binder.binding)
            .collect();
        expressions.iter().filter_map(move |expr| match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) if !bound.contains(&binding) => {
                Some(binding)
            }
            _ => None,
        })
    }
}
