use super::fragment::{Code, Fragment, Precedence};
use super::types::{RustTypes, TypePosition};
use crate::types::{Type, TypedLambda};

pub(super) struct TryScope {
    result_type: String,
}

impl TryScope {
    pub(super) fn of(lambda: &TypedLambda, ty: &Type, types: &RustTypes) -> Option<Self> {
        if !lambda.body.contains_try() {
            return None;
        }
        let Type::Function(_, _, result) = ty else {
            unreachable!("a function literal has a function type")
        };
        Some(Self {
            result_type: types.show(result, TypePosition::Value),
        })
    }

    pub(super) fn result_annotation(&self) -> String {
        format!("-> {} ", self.result_type)
    }

    pub(super) fn called_around(&self, block: Code) -> Code {
        let mut call = vec![Fragment::Text(format!("(|| {}", self.result_annotation()))];
        call.extend(block.fragments);
        call.push(Fragment::Text(")()".to_string()));
        Code {
            fragments: call,
            precedence: Precedence::Atom,
            bare_struct_literal: false,
        }
    }
}
