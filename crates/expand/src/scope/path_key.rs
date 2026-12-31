use super::saved_key::SavedKey;
use super::tagged_text::TaggedText;
use super::text_hash::TextHash;

#[derive(Clone, Copy)]
pub(super) struct PathKey<'a>(TaggedText<'a>);

impl<'a> PathKey<'a> {
    pub(super) fn new(path: &'a str) -> Self {
        Self(TaggedText::new(path, TextHash::UNTAGGED))
    }
}

impl<'a> SavedKey<'a> for PathKey<'a> {
    fn tagged(self) -> TaggedText<'a> {
        self.0
    }
}
