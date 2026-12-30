use crate::ownership::loans::BorrowOrigin;
use crate::source::Span;

pub enum BindingSource {
    Parameter(Span),
    Origins(Vec<BorrowOrigin>),
    Unknown,
}
