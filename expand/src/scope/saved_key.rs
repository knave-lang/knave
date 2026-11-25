use super::text_hash::TextHash;

pub(super) trait SavedKey<'a>: Copy {
    fn text(self) -> &'a str;

    fn tag(self) -> u32;

    fn hash(self) -> TextHash;
}
