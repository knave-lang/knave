use super::text_hash::TextHash;

#[derive(Clone, Copy)]
pub(super) struct TaggedText<'a> {
    text: &'a str,
    tag: u32,
    hash: TextHash,
}

impl<'a> TaggedText<'a> {
    pub(super) fn new(text: &'a str, tag: u32) -> Self {
        Self {
            text,
            tag,
            hash: TextHash::of(text, tag),
        }
    }

    pub(super) fn text(self) -> &'a str {
        self.text
    }

    pub(super) fn tag(self) -> u32 {
        self.tag
    }

    pub(super) fn hash(self) -> TextHash {
        self.hash
    }
}
