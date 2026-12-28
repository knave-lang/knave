use crate::emit::argument_list::ArgumentList;
use crate::emit::fragment::{Code, Fragment};

pub(super) enum EarlyStep {
    Block(Vec<Fragment>),
    Match(Vec<(Code, Code)>),
}

impl EarlyStep {
    pub(super) fn in_its_own_block(statements: Vec<Fragment>) -> Self {
        if statements.is_empty() {
            return Self::Block(statements);
        }
        let mut block = vec![Fragment::Newline];
        block.extend(Fragment::braced(statements));
        Self::Block(block)
    }

    pub(super) fn joined(self, next: Self) -> Result<Self, (Self, Self)> {
        match (self, next) {
            (Self::Block(mut statements), Self::Block(later)) => {
                statements.extend(later);
                Ok(Self::Block(statements))
            }
            (Self::Match(mut bound), Self::Match(later)) => {
                bound.extend(later);
                Ok(Self::Match(bound))
            }
            apart => Err(apart),
        }
    }

    pub(super) fn before(self, call: Code) -> Code {
        match self {
            Self::Block(statements) => Self::in_a_block(statements, call),
            Self::Match(bound) => Self::in_a_match(bound, call),
        }
    }

    fn in_a_block(mut statements: Vec<Fragment>, call: Code) -> Code {
        statements.push(Fragment::Newline);
        statements.extend(call.fragments);
        Code::block(Fragment::braced(statements))
    }

    fn in_a_match(bound: Vec<(Code, Code)>, call: Code) -> Code {
        let (names, values): (Vec<Code>, Vec<Code>) = bound.into_iter().unzip();
        let mut arm = Self::tuple(names).fragments;
        arm.push(Fragment::Text(" => ".to_string()));
        arm.extend(call.fragments);
        let mut fragments = vec![Fragment::Text("match ".to_string())];
        fragments.extend(Self::tuple(values).fragments);
        fragments.push(Fragment::Text(" ".to_string()));
        fragments.extend(Fragment::braced_statement(arm));
        Code::block(fragments)
    }

    fn tuple(mut parts: Vec<Code>) -> Code {
        if parts.len() == 1 {
            return parts.remove(0).into_head();
        }
        ArgumentList::of(parts).after(Code::atom(""))
    }
}
