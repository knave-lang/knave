#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IteratorDrop {
    Plain,
    Unknown,
}

impl IteratorDrop {
    pub fn is_plain(self) -> bool {
        self == Self::Plain
    }

    pub fn of_each(parts: impl IntoIterator<Item = Self>) -> Self {
        if parts.into_iter().all(Self::is_plain) {
            Self::Plain
        } else {
            Self::Unknown
        }
    }
}

#[cfg(test)]
mod tests {
    use super::IteratorDrop::{self, Plain, Unknown};

    #[test]
    fn parts_drop_plainly_only_together() {
        assert_eq!(IteratorDrop::of_each([]), Plain);
        assert_eq!(IteratorDrop::of_each([Plain, Plain]), Plain);
        assert_eq!(IteratorDrop::of_each([Plain, Unknown]), Unknown);
    }
}
