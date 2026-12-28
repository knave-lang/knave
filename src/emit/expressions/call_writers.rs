use super::{ArgumentRole, ExpressionEmitter};
use crate::emit::argument_writer::ArgumentWriter;
use crate::emit::coerced_parameters::CoercedParameters;
use crate::emit::emitted_value::EmittedValue;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::function_holder::FunctionHolder;
use crate::emit::given_function::GivenFunction;
use crate::emit::hidden_functions::HiddenFunctions;
use crate::emit::plain_arguments::PlainCallWriter;
use crate::emit::preceded_function::PrecedingStep;
use crate::emit::prologue::Prologue;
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

    fn function_after_statements(
        &mut self,
        argument: &TypedArgument,
    ) -> Option<(Vec<Fragment>, TypedArgument)> {
        let preceded = GivenFunction::new(self.program).after_statements(&argument.value)?;
        self.locals.enter();
        let statements = (preceded.steps().iter())
            .flat_map(|step| match step {
                PrecedingStep::Items(items) => self.leading_statements(items),
                PrecedingStep::SureArm(value, pattern) => {
                    let (mut binding, prologue) = self.sure_arm_binding(value, pattern);
                    binding.extend(prologue.iter().flat_map(Prologue::fragments));
                    binding
                }
            })
            .collect();
        self.locals.leave();
        Some((
            statements,
            argument.with_expression(preceded.function().clone()),
        ))
    }

    fn holder_type(&mut self, holder: &FunctionHolder) -> Option<String> {
        let parameter = CoercedParameters::new(self.plan).type_with_its_borrow(holder);
        let ty = (self.unnamed_closures).left_out_of(&parameter, holder.value());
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

    fn loses_its_type_in_a_let(&mut self, holder: &FunctionHolder) -> bool {
        CoercedParameters::new(self.plan).declares_a_function(holder)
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
