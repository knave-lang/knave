use super::written_value::WrittenValue;
use crate::types::TypeVar;

#[derive(Default)]
pub(super) enum SlotPlace {
    #[default]
    Single,
    Choice,
    List,
    Read {
        written: WrittenValue,
        holder: TypeVar,
    },
}

impl SlotPlace {
    pub(super) fn takes_any(&self) -> bool {
        matches!(self, Self::Choice | Self::List)
    }

    pub(super) fn is_list(&self) -> bool {
        matches!(self, Self::List)
    }

    pub(super) fn written_at(&self) -> Option<&WrittenValue> {
        match self {
            Self::Read { written, .. } => Some(written),
            _ => None,
        }
    }

    pub(super) fn holder(&self) -> Option<TypeVar> {
        match self {
            Self::Read { holder, .. } => Some(*holder),
            _ => None,
        }
    }
}
