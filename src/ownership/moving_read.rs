use crate::source::Span;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct MovingRead {
    span: Span,
    read: *const TypedExpr,
}

impl MovingRead {
    pub fn of(read: &TypedExpr) -> Self {
        Self {
            span: read.span,
            read,
        }
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn is(&self, read: &TypedExpr) -> bool {
        std::ptr::eq(self.read, read)
    }
}
