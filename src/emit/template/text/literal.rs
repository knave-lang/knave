#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit::template::text) enum Literal {
    Outside,
    String,
    Character,
}

impl Literal {
    pub fn closes(self, character: char) -> bool {
        match self {
            Literal::Outside => false,
            Literal::String => character == '"',
            Literal::Character => character == '\'',
        }
    }
}
