use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use super::kept_borrows::KeptBorrows;
use super::subtree::Subtree;
use crate::core::BindingId;
use crate::types::{
    PassedCall, Type, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct CoercedReads<'p> {
    program: &'p TypedProgram,
    depths_of_nested_locals: OnceCell<FxHashMap<BindingId, usize>>,
}

impl<'p> CoercedReads<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            depths_of_nested_locals: OnceCell::new(),
        }
    }

    pub fn layers_coerced_away(&self, read: &TypedExpr, kept: &dyn KeptBorrows) -> usize {
        if !read.ty.is_reference() {
            return 0;
        }
        self.depth_before_coercion(read, kept)
            .saturating_sub(read.ty.depth_of_references_and_muts())
    }

    fn depth_before_coercion(&self, read: &TypedExpr, kept: &dyn KeptBorrows) -> usize {
        match &read.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                (self.depths_of_nested_locals().get(binding).copied()).unwrap_or_default()
            }
            TypedExprKind::Deref(reference) => {
                reference.ty.referent().depth_of_references_and_muts()
            }
            TypedExprKind::Control(control) => Self::depth_of_a_branch(control),
            _ => (PassedCall::of(read))
                .and_then(|call| kept.result_before_coercion(call.callee))
                .map_or(0, Type::depth_of_references_and_muts),
        }
    }

    fn depth_of_a_branch(control: &TypedControl) -> usize {
        let given: Vec<&TypedExpr> = match control {
            TypedControl::Block(block) => block.tail().into_iter().collect(),
            TypedControl::If(_, then, otherwise) => vec![then, otherwise],
            TypedControl::Match(matched) => {
                (matched.arms.iter().filter_map(|arm| arm.body.tail())).collect()
            }
        };
        (given
            .iter()
            .map(|branch| branch.ty.depth_of_references_and_muts()))
        .max()
        .unwrap_or_default()
    }

    fn depths_of_nested_locals(&self) -> &FxHashMap<BindingId, usize> {
        self.depths_of_nested_locals.get_or_init(|| {
            (self.program.modules.iter())
                .flat_map(|module| &module.definitions)
                .flat_map(|definition| Subtree::of(&definition.value))
                .flat_map(TypedExpr::binders)
                .filter(|binder| binder.ty.referent().is_reference())
                .map(|binder| (binder.binding, binder.ty.depth_of_references_and_muts()))
                .collect()
        })
    }
}
