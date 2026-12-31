use crate::core::{BindingId, PatternArguments};
use crate::source::Span;

pub(in crate::types) struct ShortPattern<'a> {
    pub(in crate::types) name: &'a str,
    pub(in crate::types) candidates: &'a [BindingId],
    pub(in crate::types) written: &'a PatternArguments,
    pub(in crate::types) span: Span,
}
