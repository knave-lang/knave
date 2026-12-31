use super::fragment::{Code, Fragment};
use super::try_scope::TryScope;

pub(super) enum InlinedBody {
    Loop(Vec<Fragment>),
    Plain(Code),
}

impl InlinedBody {
    pub(super) fn into_code(self) -> Code {
        match self {
            Self::Loop(fragments) => Code::block(fragments),
            Self::Plain(code) => code,
        }
    }

    pub(super) fn into_scoped(self, scope: Option<&TryScope>) -> Code {
        match scope {
            Some(scope) => scope.called_around(self.into_block()),
            None => self.into_code(),
        }
    }

    fn into_block(self) -> Code {
        match self {
            Self::Loop(fragments) => Code::block(Fragment::braced_statement(fragments)),
            Self::Plain(code) => code,
        }
    }
}

pub(super) struct InlinedLambda<T> {
    pub parameters: Vec<T>,
    pub body: InlinedBody,
}
