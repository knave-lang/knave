use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

#[derive(Clone, Default)]
pub struct BoundClosures<'w> {
    lambdas: FxHashMap<BindingId, Vec<&'w TypedLambda>>,
}

impl<'w> BoundClosures<'w> {
    pub fn bind(&mut self, binding: BindingId, value: &'w TypedExpr) {
        if let Some(lambdas) = self.lambdas_of(value) {
            self.lambdas.insert(binding, lambdas);
        }
    }

    pub fn lambdas_of(&self, value: &'w TypedExpr) -> Option<Vec<&'w TypedLambda>> {
        match &value.kind {
            TypedExprKind::Fn(lambda) => Some(vec![lambda.as_ref()]),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.lambdas.get(binding).cloned(),
            TypedExprKind::Control(control) => self.lambdas_chosen_by(control),
            _ => None,
        }
    }

    fn lambdas_chosen_by(&self, control: &'w TypedControl) -> Option<Vec<&'w TypedLambda>> {
        match control {
            TypedControl::Block(block) => self.lambdas_ending(block),
            TypedControl::If(_, then, otherwise) => {
                Self::all([self.lambdas_of(then), self.lambdas_of(otherwise)])
            }
            TypedControl::Match(matched) => Self::all(
                matched
                    .arms
                    .iter()
                    .map(|arm| self.lambdas_ending(&arm.body)),
            ),
        }
    }

    fn lambdas_ending(&self, block: &'w TypedBlock) -> Option<Vec<&'w TypedLambda>> {
        self.lambdas_of(block.tail()?)
    }

    fn all(
        branches: impl IntoIterator<Item = Option<Vec<&'w TypedLambda>>>,
    ) -> Option<Vec<&'w TypedLambda>> {
        let known: Option<Vec<_>> = branches.into_iter().collect();
        Some(known?.concat())
    }
}
