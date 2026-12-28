use std::cell::OnceCell;

use crate::ownership::bound_locals::BoundLocals;
use crate::types::owners::BuiltParts;
use crate::types::{TypedBlock, TypedExpr};

pub(super) struct RegionLocals<'b, 'p, 'e> {
    region: Region<'e>,
    parts: &'b BuiltParts<'p>,
    bound: OnceCell<BoundLocals<'b, 'p, 'e>>,
}

enum Region<'e> {
    Value(&'e TypedExpr),
    Body(&'e TypedBlock),
}

impl<'b, 'p, 'e> RegionLocals<'b, 'p, 'e> {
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
        }
    }

    pub(super) fn bound(&self) -> &BoundLocals<'b, 'p, 'e> {
        self.bound.get_or_init(|| match self.region {
            Region::Value(value) => BoundLocals::in_value(value, self.parts),
            Region::Body(body) => BoundLocals::in_body(body, self.parts),
        })
    }
}
