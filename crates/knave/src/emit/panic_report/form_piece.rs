pub(super) enum FormPiece {
    End,
    Arithmetic,
    Index,
    Other,
}

impl FormPiece {
    pub(super) fn after_an_operand(rest: &[u8]) -> Self {
        if rest.starts_with(b"[") {
            Self::Index
        } else if Self::starts_with_arithmetic(rest) {
            Self::Arithmetic
        } else if Self::starts_with_an_operator(rest) {
            Self::End
        } else {
            Self::Other
        }
    }

    fn starts_with_an_operator(rest: &[u8]) -> bool {
        matches!(
            rest,
            [
                b'+' | b'-' | b'*' | b'/' | b'%' | b'<' | b'>' | b'&' | b'|' | b'^',
                ..
            ] | [b'!', b'=', ..]
                | [b'.', b'.', ..]
        )
    }

    fn starts_with_arithmetic(rest: &[u8]) -> bool {
        match rest {
            [b'-', b'>', ..] => false,
            [b'+' | b'-' | b'*' | b'/' | b'%', ..] => true,
            _ => rest.starts_with(b"<<") || rest.starts_with(b">>"),
        }
    }
}
