use super::holdings::Holdings;
use crate::types::Type;

#[derive(Clone, Copy)]
pub struct MatchedValue<'h> {
    ty: &'h Type,
    held: &'h Holdings,
}

impl<'h> MatchedValue<'h> {
    pub fn new(ty: &'h Type, held: &'h Holdings) -> Self {
        Self { ty, held }
    }

    pub fn ty(&self) -> &'h Type {
        self.ty
    }

    pub fn held(&self) -> &'h Holdings {
        self.held
    }

    pub fn holds_nothing(&self) -> bool {
        *self.held == Holdings::default()
    }
}
