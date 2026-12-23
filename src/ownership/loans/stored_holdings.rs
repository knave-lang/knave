use super::holdings::Holdings;
use crate::core::BindingId;
use crate::source::Span;

pub struct StoredHoldings {
    pub target: BindingId,
    pub held: Holdings,
    pub written_at: Span,
}
