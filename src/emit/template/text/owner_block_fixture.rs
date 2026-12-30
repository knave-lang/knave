use super::OwnerBlock;
use crate::emit::fragment::{Code, Precedence};

pub(in crate::emit) struct OwnerBlockFixture;

impl OwnerBlockFixture {
    pub fn block() -> Code {
        OwnerBlock::around(Code::atom("{ &v }"))
    }

    pub fn indexed() -> Code {
        Code::joined(vec![Self::block(), Code::atom("[0]")], Precedence::Atom)
    }
}
