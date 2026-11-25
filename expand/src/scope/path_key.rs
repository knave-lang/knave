use super::saved_key::SavedKey;
use super::text_hash::TextHash;

#[derive(Clone, Copy)]
pub(super) struct PathKey<'a> {
    path: &'a str,
    hash: TextHash,
}

impl<'a> PathKey<'a> {
    pub(super) fn new(path: &'a str) -> Self {
        Self {
            path,
            hash: TextHash::of(path, TextHash::UNTAGGED),
        }
    }
}

impl<'a> SavedKey<'a> for PathKey<'a> {
    fn text(self) -> &'a str {
        self.path
    }

    fn tag(self) -> u32 {
        TextHash::UNTAGGED
    }

    fn hash(self) -> TextHash {
        self.hash
    }
}
