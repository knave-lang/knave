#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemSource {
    Unknown,
    SingleValue,
    Capture,
    BorrowedPlace,
    BorrowedTemporary,
    UnnamedField,
    StoredReference,
    StoredUnnamedField,
    NamedReference,
    NamedCollection,
    CallbackOverAName,
}

impl ItemSource {
    pub fn then(self, later: Self) -> Self {
        match (self, later) {
            (_, Self::Unknown)
            | (Self::StoredReference | Self::StoredUnnamedField, _)
            | (
                Self::NamedCollection,
                Self::BorrowedPlace | Self::BorrowedTemporary | Self::UnnamedField,
            )
            | (
                Self::BorrowedTemporary | Self::UnnamedField,
                Self::SingleValue | Self::NamedReference,
            ) => self,
            (Self::CallbackOverAName, _) if later != Self::Capture => self,
            (_, Self::NamedReference) => Self::NamedCollection,
            _ => later,
        }
    }

    pub fn has_a_name(self) -> bool {
        matches!(self, Self::NamedReference | Self::NamedCollection)
    }

    pub fn through_a_callback(self) -> Self {
        match self {
            Self::NamedCollection => Self::CallbackOverAName,
            _ => self,
        }
    }

    pub fn is_named(self) -> bool {
        matches!(self, Self::NamedCollection | Self::CallbackOverAName)
    }
}

#[cfg(test)]
mod tests {
    use super::ItemSource;

    #[test]
    fn a_later_read_replaces_a_source_that_no_callback_read() {
        let named = ItemSource::NamedCollection;
        let single = ItemSource::SingleValue;
        assert_eq!(named.then(single), single);
        assert_eq!(single.then(named), named);
        assert_eq!(named.then(ItemSource::Unknown), named);
    }

    #[test]
    fn only_a_capture_replaces_the_name_that_a_callback_read() {
        let read = ItemSource::NamedCollection.through_a_callback();
        assert!(read.is_named());
        assert_eq!(read.then(ItemSource::SingleValue), read);
        assert_eq!(read.then(ItemSource::NamedCollection), read);
        assert_eq!(read.then(ItemSource::Capture), ItemSource::Capture);
    }

    #[test]
    fn a_reference_gives_its_name_to_every_item_but_those_of_a_borrowed_temporary() {
        let read = |borrowed: ItemSource| borrowed.then(ItemSource::NamedReference);
        let temporary = ItemSource::BorrowedTemporary;
        assert_eq!(read(temporary), temporary);
        assert_eq!(read(temporary.then(ItemSource::SingleValue)), temporary);
        for named in [ItemSource::Unknown, ItemSource::BorrowedPlace] {
            assert_eq!(read(named), ItemSource::NamedCollection);
            assert_eq!(read(temporary.then(ItemSource::BorrowedPlace)), read(named));
        }
    }

    #[test]
    fn a_borrow_keeps_the_name_that_its_items_were_read_from() {
        let named = ItemSource::NamedCollection;
        for borrow in [ItemSource::BorrowedPlace, ItemSource::BorrowedTemporary] {
            assert_eq!(named.then(borrow), named);
            assert_eq!(borrow.then(named), named);
            assert_eq!(
                ItemSource::CallbackOverAName.then(borrow),
                ItemSource::CallbackOverAName
            );
            assert!(!borrow.is_named());
        }
    }

    #[test]
    fn a_callback_over_a_source_without_a_name_gives_it_none() {
        for source in [
            ItemSource::Unknown,
            ItemSource::SingleValue,
            ItemSource::Capture,
        ] {
            assert_eq!(source.through_a_callback(), source);
            assert!(!source.is_named());
        }
    }

    #[test]
    fn a_stored_reference_never_takes_a_name() {
        for stored in [ItemSource::StoredReference, ItemSource::StoredUnnamedField] {
            for later in [ItemSource::NamedReference, ItemSource::BorrowedPlace] {
                assert_eq!(stored.then(later), stored);
            }
            assert!(!stored.is_named());
        }
    }

    #[test]
    fn an_unnamed_field_takes_a_name_only_from_a_borrow_of_a_place() {
        let field = ItemSource::UnnamedField;
        assert_eq!(field.then(ItemSource::NamedReference), field);
        assert_eq!(field.then(ItemSource::SingleValue), field);
        assert_eq!(
            field.then(ItemSource::BorrowedPlace),
            ItemSource::BorrowedPlace
        );
        assert_eq!(
            ItemSource::NamedCollection.then(field),
            ItemSource::NamedCollection
        );
    }
}
