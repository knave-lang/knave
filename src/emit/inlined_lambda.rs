use super::fragment::{Code, Fragment};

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
}

pub(super) struct InlinedLambda<T> {
    pub parameters: Vec<T>,
    pub body: InlinedBody,
}
