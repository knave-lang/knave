use rustc_hash::FxHashMap;

use super::known_closure::KnownClosure;
use super::lifetime_sharing::LifetimeSharing;
use crate::core::BindingId;
use crate::types::{TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Default)]
pub struct ClosuresByName<'w> {
    closures: FxHashMap<BindingId, Vec<KnownClosure<'w>>>,
}

impl<'w> ClosuresByName<'w> {
    pub fn bind(&mut self, binding: BindingId, value: &'w TypedExpr) {
        if let Some(closures) = self.closures_of(value) {
            self.closures.insert(binding, Self::shared(closures));
        }
    }

    pub fn closures_of(&self, value: &'w TypedExpr) -> Option<Vec<KnownClosure<'w>>> {
        match &value.kind {
            TypedExprKind::Fn(lambda) => Some(vec![KnownClosure {
                lambda,
                ty: &value.ty,
                sharing: LifetimeSharing::Separate,
            }]),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.closures.get(binding).cloned(),
            TypedExprKind::Control(control) => self.closures_chosen_by(control),
            _ => None,
        }
    }

    fn closures_chosen_by(&self, control: &'w TypedControl) -> Option<Vec<KnownClosure<'w>>> {
        match control {
            TypedControl::Block(block) => self.closures_ending(block),
            TypedControl::If(_, then, otherwise) => {
                Self::chosen([self.closures_of(then), self.closures_of(otherwise)])
            }
            TypedControl::Match(matched) => Self::chosen(
                matched
                    .arms
                    .iter()
                    .map(|arm| self.closures_ending(&arm.body)),
            ),
        }
    }

    fn closures_ending(&self, block: &'w TypedBlock) -> Option<Vec<KnownClosure<'w>>> {
        self.closures_of(block.tail()?)
    }

    fn chosen(
        branches: impl IntoIterator<Item = Option<Vec<KnownClosure<'w>>>>,
    ) -> Option<Vec<KnownClosure<'w>>> {
        let known: Option<Vec<_>> = branches.into_iter().collect();
        Some(Self::shared(known?.concat()))
    }

    fn shared(closures: Vec<KnownClosure<'w>>) -> Vec<KnownClosure<'w>> {
        closures
            .into_iter()
            .map(|closure| KnownClosure {
                sharing: LifetimeSharing::Shared,
                ..closure
            })
            .collect()
    }
}
