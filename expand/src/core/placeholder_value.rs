use super::autoborrowed_receiver::AutoborrowedReceiver;
use super::template::ParsedTemplate;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceholderValue {
    Place,
    Literal,
    Borrow,
    Computed,
}

impl PlaceholderValue {
    pub(super) fn written_in(self, template: &ParsedTemplate, argument: usize) -> Self {
        match self {
            Self::Borrow if AutoborrowedReceiver::of(template).is(argument) => Self::Place,
            Self::Borrow | Self::Literal if template.borrows(argument) => Self::Place,
            _ => self,
        }
    }

    pub(super) fn lasts_while_shared(self) -> bool {
        matches!(self, Self::Place | Self::Literal)
    }

    pub(super) fn lasts_while_changed(self) -> bool {
        self == Self::Place
    }
}
