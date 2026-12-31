pub(super) struct TypeArgumentList;

impl TypeArgumentList {
    pub(super) fn length_at_the_start_of(text: &[u8]) -> usize {
        let mut depth = 0;
        let mut length = 0;
        while length < text.len() {
            let is_arrow = text[..length].ends_with(b"-");
            match text[length] {
                b'<' => depth += 1,
                b'>' if !is_arrow => depth -= 1,
                _ => {}
            }
            length += 1;
            if depth == 0 && text[length - 1] == b'>' {
                break;
            }
        }
        length
    }
}
