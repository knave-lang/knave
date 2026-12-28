use std::cell::OnceCell;

use super::lifted_lets::LiftedLets;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::types::owners::BuiltParts;
use crate::types::{TypedBlock, TypedExpr};

pub(super) struct BlockLocals<'b, 'p, 'e> {
    region: Region<'e>,
    parts: &'b BuiltParts<'p>,
    bound: OnceCell<BoundLocals<'b, 'p, 'e>>,
    lifted: LiftedLets,
}

enum Region<'e> {
    Value(&'e TypedExpr),
    Body(&'e TypedBlock),
}

impl<'b, 'p, 'e> BlockLocals<'b, 'p, 'e> {
    pub(super) fn in_value(value: &'e TypedExpr, parts: &'b BuiltParts<'p>) -> Self {
        Self::within(Region::Value(value), parts)
    }

    pub(super) fn in_body(body: &'e TypedBlock, parts: &'b BuiltParts<'p>) -> Self {
        Self::within(Region::Body(body), parts)
    }

    fn within(region: Region<'e>, parts: &'b BuiltParts<'p>) -> Self {
        Self {
            region,
            parts,
            bound: OnceCell::new(),
            lifted: LiftedLets::default(),
        }
    }

    pub(super) fn lifting(self, lifted: LiftedLets) -> Self {
        Self { lifted, ..self }
    }

    pub(super) fn lift_no_let(&self) -> bool {
        self.lifted.is_empty()
    }

    pub(super) fn bound(&self) -> &BoundLocals<'b, 'p, 'e> {
        self.bound.get_or_init(|| match self.region {
            Region::Value(value) => BoundLocals::in_value(value, self.parts),
            Region::Body(body) => BoundLocals::in_body(body, self.parts),
        })
    }

    pub(super) fn owner(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        (self.bound().owner(local)).filter(|_| !self.lifted.include(local))
    }

    pub(super) fn reference_let(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        self.value_of(local).filter(|_| local.ty.is_reference())
    }

    pub(super) fn value_of(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        match self.bound().of(local) {
            Some(BoundLocal::Value(value)) => Some(value),
            _ => None,
        }
    }
}
