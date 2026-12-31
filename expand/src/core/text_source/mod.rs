mod text_author;

pub use text_author::TextAuthor;

use super::TextOrigin;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TextSource {
    pub origin: TextOrigin,
    pub author: TextAuthor,
}

impl TextSource {
    pub const COMPILER: Self = Self {
        origin: TextOrigin::Embedded,
        author: TextAuthor::Compiler,
    };
    pub const PROGRAM: Self = Self {
        origin: TextOrigin::Written,
        author: TextAuthor::Program,
    };
}
