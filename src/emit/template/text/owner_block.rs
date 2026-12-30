use crate::core::TextOrigin;
#[cfg(test)]
use crate::emit::fragment::Precedence;
use crate::emit::fragment::{Code, Fragment, Nesting};

pub(in crate::emit) struct OwnerBlock;

impl OwnerBlock {
    pub fn marked(code: Code, origin: TextOrigin) -> Code {
        if origin != TextOrigin::OwnerBlock {
            return code;
        }
        Code {
            fragments: vec![Fragment::Nested(Nesting::OwnerBlock, code.fragments)],
            ..code
        }
    }

    #[cfg(test)]
    pub fn indexed() -> Code {
        let block = Self::marked(Code::atom("{ &v }"), TextOrigin::OwnerBlock);
        Code::joined(vec![block, Code::atom("[0]")], Precedence::Atom)
    }
}
