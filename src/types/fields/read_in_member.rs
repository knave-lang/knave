use crate::core::BindingId;
use crate::source::Span;

pub(in crate::types) type ReadInMember = (Option<BindingId>, Span);
