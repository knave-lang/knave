use super::fragment::{Code, Fragment};
use crate::types::Type;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LoopExit {
    Return,
    Break,
}

impl LoopExit {
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Return => "return",
            Self::Break => "break",
        }
    }

    pub fn with_value(self, value: Code, ty: &Type) -> Code {
        let mut fragments = Vec::new();
        if *ty == Type::unit() {
            fragments.extend(value.fragments);
            fragments.push(Fragment::Text(";".to_string()));
            fragments.push(Fragment::Newline);
            fragments.push(Fragment::Text(format!("{};", self.keyword())));
        } else {
            fragments.push(Fragment::Text(format!("{} ", self.keyword())));
            fragments.extend(value.fragments);
            fragments.push(Fragment::Text(";".to_string()));
        }
        Code::block(fragments)
    }
}
