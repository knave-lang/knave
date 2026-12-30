use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::subtree::Subtree;
use crate::types::{
    PassedCall, Type, TypedArgument, TypedBinder, TypedControl, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
};

pub struct KeptReads<'p> {
    program: &'p TypedProgram,
    kept: Box<dyn KeptBorrows + 'p>,
    depths_of_coerced_locals: OnceCell<FxHashMap<BindingId, usize>>,
}

impl<'p> KeptReads<'p> {
    pub fn new(program: &'p TypedProgram, kept: impl KeptBorrows + 'p) -> Self {
        Self {
            program,
            kept: Box::new(kept),
            depths_of_coerced_locals: OnceCell::new(),
        }
    }

    pub fn program(&self) -> &'p TypedProgram {
        self.program
    }

    pub fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool {
        self.kept.part_keeps_every_borrow(part, whole)
    }

    pub fn capture_keeps_a_borrow_of(&self, local: &Type) -> bool {
        self.kept.capture_keeps_a_borrow_of(local)
    }

    pub fn written_borrow_keeps_the_loans_of(&self, lent: &TypedExpr) -> bool {
        self.kept.written_borrow_keeps_the_loans_of(lent)
    }

    pub fn recur_reads(&self, argument: &TypedArgument, name: &TypedBinder) -> bool {
        self.kept.recur_reads(argument, name)
    }

    pub fn layers_coerced_away(&self, read: &TypedExpr) -> usize {
        if !read.ty.is_reference() {
            return 0;
        }
        self.depth_before_coercion(read)
            .saturating_sub(read.ty.depth_of_references_and_muts())
    }

    fn depth_before_coercion(&self, read: &TypedExpr) -> usize {
        match &read.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                (self.depths_of_coerced_locals().get(binding).copied()).unwrap_or_default()
            }
            TypedExprKind::Deref(reference) => {
                reference.ty.referent().depth_of_references_and_muts()
            }
            TypedExprKind::Control(control) => Self::depth_of_a_branch(control),
            _ => (PassedCall::of(read))
                .and_then(|call| self.kept.result_before_coercion(call.callee))
                .map_or(0, Type::depth_of_references_and_muts),
        }
    }

    fn depth_of_a_branch(control: &TypedControl) -> usize {
        let given: Vec<&TypedExpr> = match control {
            TypedControl::Block(block) => block.tail().into_iter().collect(),
            TypedControl::If(_, then, otherwise) => vec![then, otherwise],
            TypedControl::Match(_) => Vec::new(),
        };
        (given
            .iter()
            .map(|branch| branch.ty.depth_of_references_and_muts()))
        .max()
        .unwrap_or_default()
    }

    fn depths_of_coerced_locals(&self) -> &FxHashMap<BindingId, usize> {
        self.depths_of_coerced_locals.get_or_init(|| {
            let coerced = self.program.coercions.locals();
            if coerced.is_empty() {
                return FxHashMap::default();
            }
            (self.program.modules.iter())
                .flat_map(|module| &module.definitions)
                .flat_map(|definition| Subtree::of(&definition.value))
                .flat_map(TypedExpr::binders)
                .filter(|binder| coerced.contains(&binder.binding))
                .map(|binder| (binder.binding, binder.ty.depth_of_references_and_muts()))
                .collect()
        })
    }
}
