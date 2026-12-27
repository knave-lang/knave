use super::{ArgumentRole, ExpressionEmitter};
use crate::emit::argument_writer::ArgumentWriter;
use crate::emit::coerced_parameters::CoercedParameters;
use crate::emit::emitted_value::EmittedValue;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::function_holder::FunctionHolder;
use crate::emit::given_function::GivenFunction;
use crate::emit::hidden_functions::HiddenFunctions;
use crate::emit::plain_arguments::PlainCallWriter;
use crate::emit::trait_call_writer::TraitCallWriter;
use crate::emit::type_context::TypeContext;
use crate::emit::types::TypePosition;
use crate::types::{
    Type, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
};

impl ArgumentWriter for ExpressionEmitter<'_> {
    fn temporary(&mut self, base: &str) -> String {
        self.locals.temporary(base)
    }

    fn lifted_argument(&mut self, argument: &TypedArgument) -> (Vec<Fragment>, TypedArgument) {
        let (statements, argument) = self.lifted(argument);
        (statements, argument.into_owned())
    }

    fn function_after_statements(
        &mut self,
        argument: &TypedArgument,
    ) -> Option<(Vec<Fragment>, TypedArgument)> {
        let given = GivenFunction::new(self.program).after_statements(&argument.value)?;
        let function = argument.with_expression(given.clone());
        Some((self.statements_before_the_tail(&argument.value), function))
    }

    fn holder_type(&mut self, holder: &FunctionHolder) -> Option<String> {
        let ty = (self.unnamed_closures).left_out_of(&holder.parameter(), holder.value());
        (ty.holds_function()).then(|| self.types().show(&ty, TypePosition::Value))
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

    fn loses_its_type_in_a_let(
        &mut self,
        callee: &TypedExpr,
        position: usize,
        holder: &FunctionHolder,
    ) -> bool {
        CoercedParameters::new(self.plan).declares_a_function(callee, position)
            && HiddenFunctions::new(self.program, &mut self.unnamed_closures).are_in(holder.value())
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

trait TailStatements {
    fn statements_before_the_tail(&mut self, value: &TypedExpr) -> Vec<Fragment>;

    fn block_statements_before_the_tail(&mut self, block: &TypedBlock) -> Vec<Fragment>;
}

impl TailStatements for ExpressionEmitter<'_> {
    fn statements_before_the_tail(&mut self, value: &TypedExpr) -> Vec<Fragment> {
        match &value.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => {
                self.block_statements_before_the_tail(block)
            }
            TypedExprKind::Control(TypedControl::Match(matched))
                if let Some(arm) = self.sole_sure_arm(matched) =>
            {
                let (mut statements, prologue) =
                    self.sure_arm_binding(&matched.value, &arm.pattern);
                let body = self.block_statements_before_the_tail(&arm.body);
                statements.extend(Self::with_prologue(body, &prologue));
                statements
            }
            _ => Vec::new(),
        }
    }

    fn block_statements_before_the_tail(&mut self, block: &TypedBlock) -> Vec<Fragment> {
        let Some((TypedBodyItem::Expr(tail), leading)) = block.items.split_last() else {
            return Vec::new();
        };
        let mut statements = self.leading_statements(leading);
        statements.extend(self.statements_before_the_tail(tail));
        statements
    }
}
