#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemSource {
    Unknown,
    SingleValue,
    Capture,
    NamedCollection,
    CallbackOverAName,
}

impl ItemSource {
    pub fn then(self, later: Self) -> Self {
        match (self, later) {
            (_, Self::Unknown)
            | (Self::CallbackOverAName, Self::SingleValue | Self::NamedCollection) => self,
            _ => later,
        }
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
}
