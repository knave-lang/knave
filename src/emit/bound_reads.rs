use super::changed_place::ChangedPlace;
use super::fragment::{Code, Fragment};
use super::preceded_code::PrecededCode;
use crate::types::{
    Borrow, PassedCall, RustLeaf, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
};

pub(super) struct BoundReads<'e> {
    callee: &'e TypedExpr,
    statements: Vec<Fragment>,
    arguments: Vec<TypedArgument>,
}

impl<'e> BoundReads<'e> {
    pub(super) fn beside_a_change(call: PassedCall<'e>) -> Self {
        Self {
            callee: call.callee,
            statements: Vec::new(),
            arguments: call.arguments.to_vec(),
        }
    }

    pub(super) fn read_at(&self, position: usize) -> Option<TypedArgument> {
        let argument = &self.arguments[position];
        let is_written_in_place = matches!(
            argument.value.kind,
            TypedExprKind::Fn(_) | TypedExprKind::Leaf(TypedLeaf::Local(_) | TypedLeaf::Literal(_))
        );
        let is_bound = !is_written_in_place && ChangedPlace::of_argument(argument).is_none();
        is_bound.then(|| argument.clone())
    }

    pub(super) fn bind(&mut self, position: usize, temporary: &str, read: PrecededCode) {
        self.statements.push(Fragment::Newline);
        self.statements.extend(read.bind(temporary));
        let argument = &mut self.arguments[position];
        let parameters = self.callee.ty.parameters().unwrap_or_default();
        let ty = parameters.get(position).unwrap_or(&argument.value.ty);
        *argument = TypedArgument {
            value: RustLeaf::new(temporary).typed(ty.clone(), argument.value.span),
            borrow: Borrow::None,
        };
    }

    pub(super) fn call(&self) -> PassedCall<'_> {
        PassedCall {
            callee: self.callee,
            arguments: &self.arguments,
        }
    }

    pub(super) fn before(mut self, call: Code) -> Code {
        self.statements.push(Fragment::Newline);
        self.statements.extend(call.fragments);
        Code::block(Fragment::braced(self.statements))
    }
}
