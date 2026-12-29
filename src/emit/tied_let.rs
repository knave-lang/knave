use super::fragment::{Code, Fragment, Precedence};
use super::nested_function::NestedFunction;
use super::preceded_code::PrecededCode;
use super::tied_let_writer::TiedLetWriter;
use super::tied_signature::TiedSignature;
use crate::types::{TiedClosure, TypedBinder};

pub(super) struct TiedLet<'l> {
    binder: &'l TypedBinder,
    closure: TiedClosure<'l>,
    signature: TiedSignature,
}

impl<'l> TiedLet<'l> {
    pub(super) fn new(
        binder: &'l TypedBinder,
        closure: TiedClosure<'l>,
        signature: TiedSignature,
    ) -> Self {
        Self {
            binder,
            closure,
            signature,
        }
    }

    pub(super) fn code(&self, writer: &mut impl TiedLetWriter) -> Code {
        if self.closure.is_a_nested_function() {
            self.function(writer).spanned(self.closure.value().span)
        } else {
            self.closure_through_helper(writer)
        }
    }

    fn function(&self, writer: &mut impl TiedLetWriter) -> Code {
        let NestedFunction {
            name,
            parameters,
            body,
        } = writer.nested_function(self.binder, self.closure.lambda());
        let header = self.signature.function_header(&name, &parameters);
        let mut function = vec![Fragment::Text(header)];
        function.extend(Fragment::braced(body));
        Code::block(function)
    }

    fn closure_through_helper(&self, writer: &mut impl TiedLetWriter) -> Code {
        let helper = writer.helper_name(self.binder);
        let item = Fragment::Text(self.signature.helper(&helper));
        let closure = writer.untyped_closure(self.closure.lambda());
        let call = vec![
            Code::atom(self.signature.call_head(&helper)),
            closure.spanned(self.closure.value().span),
            Code::atom(")"),
        ];
        let value = PrecededCode::new(
            vec![item, Fragment::Newline],
            Code::joined(call, Precedence::Atom),
        );
        Code::block(value.bind(&writer.annotated_binding(self.binder)))
    }
}
