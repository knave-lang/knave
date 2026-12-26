use crate::source::Span;
use crate::types::HiddenValues;

#[derive(Clone, Copy)]
pub enum LaterUse {
    Read(Span),
    Dropped(HiddenValues),
}
