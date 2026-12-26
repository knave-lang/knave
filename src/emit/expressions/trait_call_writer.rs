use super::{ArgumentRole, ExpressionEmitter};
use crate::emit::fragment::Code;
use crate::emit::preceded_code::PrecededCode;
use crate::emit::trait_call::TraitCallWriter;
use crate::emit::type_context::TypeContext;
use crate::emit::types::TypePosition;
use crate::types::{Type, TypedArgument, TypedExpr};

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

    fn preceded_argument(&mut self, argument: &TypedArgument) -> PrecededCode {
        self.preceded(argument, |emitter, argument| {
            emitter.argument(argument, TypeContext::Known, ArgumentRole::Coerced)
        })
    }

    fn argument_name(&mut self, position: usize) -> String {
        self.locals.temporary(&format!("call_argument_{position}"))
    }

    fn implementation_path(&self, implementor: &Type, trait_path: &str) -> String {
        let implementor = self.types().show(implementor, TypePosition::Value);
        format!("<{implementor} as {trait_path}>")
    }
}
