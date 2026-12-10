use crate::source::Span;

#[derive(Clone, Copy)]
pub(in crate::types) enum DeriveSource {
    Inferred,
    Listed(Span),
}
