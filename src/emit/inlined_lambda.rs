use super::fragment::{Code, Fragment, Precedence};
use super::types::{RustTypes, TypePosition};
use crate::types::{Type, TypedLambda};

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

    pub(super) fn into_update(self, lambda: &TypedLambda, ty: &Type, types: &RustTypes) -> Code {
        match ty {
            Type::Function(_, _, result) if lambda.body.contains_try() => {
                self.into_try_scope(&types.show(result, TypePosition::Value))
            }
            _ => self.into_code(),
        }
    }

    fn into_try_scope(self, result_type: &str) -> Code {
        let mut scope = vec![Fragment::Text(format!("(|| -> {result_type} "))];
        scope.extend(self.into_braced());
        scope.push(Fragment::Text(")()".to_string()));
        Code {
            fragments: scope,
            precedence: Precedence::Atom,
            bare_struct_literal: false,
        }
    }

    fn into_braced(self) -> Vec<Fragment> {
        match self {
            Self::Loop(fragments) => {
                let mut contents = vec![Fragment::Newline];
                contents.extend(fragments);
                Fragment::braced(contents)
            }
            Self::Plain(code) => code.fragments,
        }
    }
}

pub(super) struct InlinedLambda<T> {
    pub parameters: Vec<T>,
    pub body: InlinedBody,
}
