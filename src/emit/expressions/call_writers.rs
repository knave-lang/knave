use super::{ArgumentRole, ExpressionEmitter};
use crate::emit::argument_writer::ArgumentWriter;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::plain_arguments::PlainCallWriter;
use crate::emit::trait_call_writer::TraitCallWriter;
use crate::emit::type_context::TypeContext;
use crate::emit::types::TypePosition;
use crate::types::{Type, TypedArgument, TypedExpr};

impl ArgumentWriter for ExpressionEmitter<'_> {
    fn temporary(&mut self, base: &str) -> String {
        self.locals.temporary(base)
    }

    fn lifted_argument(&mut self, argument: &TypedArgument) -> (Vec<Fragment>, TypedArgument) {
        let (statements, argument) = self.lifted(argument);
        (statements, argument.into_owned())
    }
}

impl PlainCallWriter for ExpressionEmitter<'_> {
    fn plain_call_argument(
        &mut self,
        callee: &TypedExpr,
        position: usize,
        argument: &TypedArgument,
    ) -> Code {
        self.call_argument(callee, position, argument)
    }
}

impl TraitCallWriter for ExpressionEmitter<'_> {
    fn indexes_in_place(&self, value: &TypedExpr) -> bool {
        self.is_borrowed_index_call(value)
    }

    fn receiver_place(&mut self, value: &TypedExpr) -> Code {
        self.place(value, TypeContext::Unknown)
    }

    fn trait_call_argument(
        &mut self,
        argument: &TypedArgument,
        context: TypeContext,
        role: ArgumentRole,
    ) -> Code {
        self.argument(argument, context, role)
    }

    fn implementation_path(&self, implementor: &Type, trait_path: &str) -> String {
        let implementor = self.types().show(implementor, TypePosition::Value);
        format!("<{implementor} as {trait_path}>")
    }
}
