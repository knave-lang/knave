use crate::ownership::closure_results::ClosureResults;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct EmptyHolders<'d> {
    results: ClosureResults<'d>,
}

impl<'d> EmptyHolders<'d> {
    pub fn new(results: ClosureResults<'d>) -> Self {
        Self { results }
    }

    pub fn include(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(leaf) => self.include_leaf(leaf),
            TypedExprKind::Variant(..) => (value.children().into_iter())
                .filter(|part| part.ty.holds_function())
                .all(|part| self.include(part)),
            _ => false,
        }
    }

    fn include_leaf(&self, leaf: &TypedLeaf) -> bool {
        match leaf {
            TypedLeaf::Rust(template) => template.leaves_each_part_open(),
            TypedLeaf::Global(name, _) => (self.results.definition(*name))
                .is_some_and(|definition| !definition.scheme.body.holds_function()),
            _ => false,
        }
    }
}
