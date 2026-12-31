pub(super) struct QuotedText;

impl QuotedText {
    pub(super) fn length_at_the_start_of(text: &[u8]) -> usize {
        match text {
            [b'\'', b'\\', _, b'\'', ..] => 4,
            [b'\'', _, b'\'', ..] => 3,
            [b'\'', ..] => 1,
            _ => Self::string_length(text),
        }
    }

    fn string_length(text: &[u8]) -> usize {
        let mut length = 1;
        while length < text.len() && text[length] != b'"' {
            length += if text[length] == b'\\' { 2 } else { 1 };
        }
        text.len().min(length + 1)
    }
}
