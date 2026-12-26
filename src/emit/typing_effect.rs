use super::computed_sources::ComputedSources;
use super::need::{Need, Settling};
use crate::types::TypedExpr;

pub(super) enum TypingEffect<'e> {
    Leaf(&'e TypedExpr, Need),
    Read(ComputedSources, Settling),
}
