use std::cell::OnceCell;

use super::BoundLocals;
use crate::types::TypedBlock;
use crate::types::owners::BuiltParts;

pub struct FunctionLocals<'b, 'p, 'e> {
    body: &'e TypedBlock,
    parts: &'b BuiltParts<'p>,
    bound: OnceCell<BoundLocals<'b, 'p, 'e>>,
}

impl<'b, 'p, 'e> FunctionLocals<'b, 'p, 'e> {
    pub fn new(body: &'e TypedBlock, parts: &'b BuiltParts<'p>) -> Self {
        Self {
            body,
            parts,
            bound: OnceCell::new(),
        }
    }

    pub fn bound(&self) -> &BoundLocals<'b, 'p, 'e> {
        self.bound
            .get_or_init(|| BoundLocals::in_body(self.body, self.parts))
    }
}
