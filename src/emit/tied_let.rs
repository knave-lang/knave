use super::fragment::{Code, Fragment, Precedence};
use super::nested_function::NestedFunction;
use super::preceded_code::PrecededCode;
use super::tied_let_writer::TiedLetWriter;
use super::tied_signature::TiedSignature;
use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedLambda};

pub(super) struct TiedLet<'l> {
    binder: &'l TypedBinder,
    closure: &'l TypedExpr,
    signature: TiedSignature,
}

impl<'l> TiedLet<'l> {
    pub(super) fn new(
        binder: &'l TypedBinder,
        closure: &'l TypedExpr,
        signature: TiedSignature,
    ) -> Self {
        Self {
            binder,
            closure,
            signature,
        }
    }

    pub(super) fn code(&self, writer: &mut impl TiedLetWriter) -> Code {
        if self.signature.has_opaque_result() {
            self.function(writer).spanned(self.closure.span)
        } else {
            self.closure_through_helper(writer)
        }
    }

    fn function(&self, writer: &mut impl TiedLetWriter) -> Code {
        let NestedFunction {
            name,
            parameters,
            body,
        } = writer.nested_function(self.binder, self.lambda());
        let header = self.signature.function_header(&name, &parameters);
        let mut function = vec![Fragment::Text(header)];
        function.extend(Fragment::braced(body));
        Code::block(function)
    }

    fn closure_through_helper(&self, writer: &mut impl TiedLetWriter) -> Code {
        let helper = writer.helper_name(self.binder);
        let item = Fragment::Text(self.signature.helper(&helper));
        let closure = writer.untyped_closure(self.lambda());
        let call = vec![
            Code::atom(self.signature.call_head(&helper)),
            closure.spanned(self.closure.span),
            Code::atom(")"),
        ];
        let value = PrecededCode::new(
            vec![item, Fragment::Newline],
            Code::joined(call, Precedence::Atom),
        );
        Code::block(value.bind(&writer.local_binding(self.binder)))
    }

    fn lambda(&self) -> &'l TypedLambda {
        let TypedExprKind::Fn(lambda) = &self.closure.kind else {
            unreachable!("only a function literal has a tied signature")
        };
        lambda
    }
}
