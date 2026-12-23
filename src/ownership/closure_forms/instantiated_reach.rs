use super::passage::Passage;
use super::reference_layers::ReferenceLayers;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy)]
pub(super) struct InstantiatedReach<'t> {
    callee: &'t TypedExpr,
    target: &'t Type,
    layers: ReferenceLayers<'t>,
}

impl<'t> InstantiatedReach<'t> {
    pub(super) fn new(
        callee: &'t TypedExpr,
        target: &'t Type,
        layers: ReferenceLayers<'t>,
    ) -> Self {
        Self {
            callee,
            target,
            layers,
        }
    }

    pub(super) fn passage(&self, parameter: &Type, depth: usize) -> Passage {
        if depth == 0 && parameter.is_reference() && self.is_a_template() {
            Passage::Certain
        } else {
            self.whole(parameter)
        }
    }

    pub(super) fn whole(&self, parameter: &Type) -> Passage {
        if self.is_a_template() && self.keeps_every_borrow_of(parameter) {
            Passage::Certain
        } else {
            Passage::Possible
        }
    }

    fn is_a_template(&self) -> bool {
        matches!(self.callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(_)))
    }

    fn keeps_every_borrow_of(&self, parameter: &Type) -> bool {
        self.target.contains(parameter)
            || (self.behind(parameter)).is_some_and(|inner| self.keeps_every_borrow_of(inner))
    }

    fn behind<'p>(&self, parameter: &'p Type) -> Option<&'p Type> {
        match parameter {
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                self.layers.hold_a_borrow(inner, 0).then_some(inner)
            }
            owned => self.layers.only_part_with_a_borrow(owned),
        }
    }
}
