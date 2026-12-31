#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TextHash(u64);

impl TextHash {
    const FACTOR: u64 = 0x517c_c1b7_2722_0a95;
    const ROTATION: u32 = 5;
    const FINAL_ROTATION: u32 = 26;
    const CHUNK: usize = size_of::<u64>();

    pub(super) const UNTAGGED: u32 = u32::MAX;

    pub(super) fn of(text: &str, tag: u32) -> Self {
        let chunks = text.as_bytes().chunks(Self::CHUNK);
        let hash = chunks.fold(0, |hash, chunk| Self::mix(hash, Self::chunk_word(chunk)));
        Self(Self::mix(hash, Self::closing_word(text.len(), tag)).rotate_left(Self::FINAL_ROTATION))
    }

    pub(super) fn first_slot(self, mask: usize) -> usize {
        let wide_mask = u64::try_from(mask).expect("a table's mask fits 64 bits");
        usize::try_from(self.0 & wide_mask).expect("a slot fits its mask")
    }

    fn closing_word(length: usize, tag: u32) -> u64 {
        (length as u64) << u32::BITS | u64::from(tag)
    }

    fn mix(hash: u64, word: u64) -> u64 {
        (hash.rotate_left(Self::ROTATION) ^ word).wrapping_mul(Self::FACTOR)
    }

    fn chunk_word(chunk: &[u8]) -> u64 {
        let mut word = [0; Self::CHUNK];
        word[..chunk.len()].copy_from_slice(chunk);
        u64::from_le_bytes(word)
    }
}

#[cfg(test)]
mod tests {
    use super::TextHash;
    use crate::core::Namespace;
    use crate::scope::saved_namespace::SavedNamespace;

    struct HashFixture;

    impl HashFixture {
        fn of_name(name: &str) -> TextHash {
            TextHash::of(name, SavedNamespace::of(Namespace::Value).code())
        }
    }

    #[test]
    fn a_hash_does_not_depend_on_the_word_size() {
        const MAP_VALUE_HASH: TextHash = TextHash(0xbac4a085bbe42db9);
        assert_eq!(HashFixture::of_name("map"), MAP_VALUE_HASH);
    }

    #[test]
    fn a_type_name_has_a_fixed_hash() {
        const MAP_TYPE_HASH: TextHash = TextHash(0x976128b00d2a20c0);
        let type_code = SavedNamespace::of(Namespace::Type).code();
        assert_eq!(TextHash::of("map", type_code), MAP_TYPE_HASH);
    }

    #[test]
    fn an_untagged_text_has_a_fixed_hash() {
        const MACROS_PATH_HASH: TextHash = TextHash(0x8b87a44fb3176fd6);
        let hash = TextHash::of("prelude/macros", TextHash::UNTAGGED);
        assert_eq!(hash, MACROS_PATH_HASH);
    }

    #[test]
    fn a_text_of_exactly_two_chunks_has_a_fixed_hash() {
        const TWO_CHUNK_HASH: TextHash = TextHash(0x1d2f75f1d58f090e);
        assert_eq!(HashFixture::of_name("sixteen-bytes-ok"), TWO_CHUNK_HASH);
    }

    #[test]
    fn a_text_past_two_chunks_has_a_fixed_hash() {
        const THREE_CHUNK_HASH: TextHash = TextHash(0xb8e2b8c46ab4ebfc);
        assert_eq!(HashFixture::of_name("eight-by-tail-one"), THREE_CHUNK_HASH);
    }

    #[test]
    fn a_trailing_zero_byte_changes_the_hash() {
        let hash = HashFixture::of_name;
        assert_ne!(hash("a"), hash("a\0"));
        assert_ne!(hash("abcdefgh"), hash("abcdefgh\0"));
    }

    #[test]
    fn a_long_text_hashes_every_chunk() {
        let hash = HashFixture::of_name;
        assert_ne!(hash("aight-by-tail-one"), hash("eight-by-tail-one"));
        assert_ne!(hash("eight-by-tail-one"), hash("eight-by-tail-two"));
    }
}
