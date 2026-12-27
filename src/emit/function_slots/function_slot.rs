use super::empty_let::EmptyLet;
use super::slot_entry::SlotEntry;
use super::written_value::WrittenValue;
use crate::types::{Type, TypeVar};

#[derive(Default)]
pub(super) struct FunctionSlot {
    pub(super) entries: Vec<SlotEntry>,
    pub(super) empty_lets: Vec<EmptyLet>,
    pub(super) written_at: Option<WrittenValue>,
    pub(super) takes_any: bool,
    pub(super) is_list: bool,
    pub(super) is_called: bool,
    pub(super) signature: Option<Type>,
    pub(super) origin: Option<Vec<Type>>,
    pub(super) holder: Option<TypeVar>,
    pub(super) joined: Option<TypeVar>,
}

impl FunctionSlot {
    pub(super) fn of_any_function() -> Self {
        Self {
            takes_any: true,
            ..Self::default()
        }
    }

    pub(super) fn of_elements() -> Self {
        Self {
            is_list: true,
            ..Self::of_any_function()
        }
    }

    pub(super) fn enter(&mut self, entry: SlotEntry) {
        self.fill_empty_lets(Some(entry));
        self.entries.push(entry);
    }

    pub(super) fn absorb(&mut self, mut other: Self) {
        self.fill_empty_lets(other.entries.first().copied());
        other.fill_empty_lets(self.entries.first().copied());
        self.entries.extend(other.entries);
        self.empty_lets.extend(other.empty_lets);
        self.is_called |= other.is_called;
        self.signature = self.signature.take().or(other.signature);
        self.origin = self.origin.take().or(other.origin);
    }

    fn fill_empty_lets(&mut self, entry: Option<SlotEntry>) {
        (self.empty_lets.iter_mut()).for_each(|empty| empty.receive(entry));
    }
}
