use crate::emit::argument_list::ArgumentList;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::given_local::GivenLocal;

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

    pub(super) fn giving(mut statements: Vec<Fragment>, locals: Vec<GivenLocal>) -> Self {
        if statements.is_empty() {
            return Self::Match(Vec::new());
        }
        let (bindings, values): (Vec<Code>, Vec<Code>) = (locals.into_iter())
            .map(|local| (local.binding, local.value))
            .unzip();
        if !values.is_empty() {
            statements.push(Fragment::Newline);
            statements.extend(Self::tuple(values).fragments);
        }
        let block = Code::block(Fragment::braced(statements));
        Self::Match(vec![(Self::tuple(bindings), block)])
    }

    pub(super) fn is_empty(&self) -> bool {
        match self {
            Self::Block(statements) => statements.is_empty(),
            Self::Match(bound) => bound.is_empty(),
        }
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
