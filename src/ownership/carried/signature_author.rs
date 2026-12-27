use crate::core::Native;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SignatureAuthor {
    Prelude,
    Program,
}

impl SignatureAuthor {
    pub fn of_template(native: Option<&Native>) -> Self {
        match native {
            Some(_) => Self::Prelude,
            None => Self::Program,
        }
    }

    pub fn is_the_prelude(self) -> bool {
        self == Self::Prelude
    }
}
