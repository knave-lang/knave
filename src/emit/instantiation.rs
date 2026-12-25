use crate::source::Span;

#[derive(Clone, Copy, Debug)]
pub(super) struct Instantiation {
    pub(super) span: Span,
    pub(super) is_whole_type: bool,
    pub(super) holds_function: bool,
}
