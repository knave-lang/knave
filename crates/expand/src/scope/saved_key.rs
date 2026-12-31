use super::tagged_text::TaggedText;

pub(super) trait SavedKey<'a>: Copy {
    fn tagged(self) -> TaggedText<'a>;
}
