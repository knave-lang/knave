use super::Instance;
use crate::source::Span;

pub(super) struct InstantiationStep {
    pub(super) instance: Instance,
    pub(super) site: Span,
    pub(super) caller: Option<usize>,
}
