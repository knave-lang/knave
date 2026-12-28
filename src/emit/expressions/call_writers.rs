use super::{ArgumentRole, ExpressionEmitter};
use crate::emit::argument_writer::ArgumentWriter;
use crate::emit::coerced_parameters::CoercedParameters;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::function_holder::FunctionHolder;
use crate::emit::given_local::GivenLocal;
use crate::emit::hidden_functions::HiddenFunctions;
use crate::emit::lifted_statements::LiftedStatements;
use crate::emit::plain_arguments::PlainCallWriter;
use crate::emit::preceded_function::{PrecededFunction, PrecedingStep};
use crate::emit::prologue::Prologue;
use crate::emit::scoped_lifts::ScopedLifts;
use crate::emit::trait_call_writer::TraitCallWriter;
use crate::emit::type_context::TypeContext;
use crate::emit::types::TypePosition;
use crate::types::{Type, TypedArgument, TypedExpr};

impl ArgumentWriter for ExpressionEmitter<'_> {
    fn temporary(&mut self, base: &str) -> String {
        self.locals.temporary(base)
    }

    fn lifted_argument(&mut self, argument: &TypedArgument) -> (LiftedStatements, TypedArgument) {
        let lifted = ScopedLifts::new(self.program, self.plan, &mut self.locals).lift(argument);
        (lifted.statements(self), lifted.into_value().into_owned())
    }

    fn statements_before(&mut self, function: &PrecededFunction) -> Vec<Fragment> {
        (function.steps().iter())
            .flat_map(|step| match step {
                PrecedingStep::Items(items) => self.leading_statements(items),
                PrecedingStep::SureArm(matched, arm) => {
                    let (mut binding, prologue) = self.sure_arm_binding(matched, arm);
                    binding.extend(prologue.iter().flat_map(Prologue::fragments));
                    binding
                }
            })
            .collect()
    }

    fn can_give_locals_to(&self, function: &PrecededFunction) -> bool {
        !function.borrows_from_its_statements(self.program)
    }

    fn locals_given_to(&mut self, function: &PrecededFunction) -> Vec<GivenLocal> {
        let mut given = function.used_locals();
        given.retain(|local| !self.locals.declared().include(*local));
        (given.into_iter())
            .filter_map(|local| {
                let name = self.locals.get(local)?;
                let mutability = Self::mutability(self.definition_locals.is_mutable(local));
                Some(GivenLocal {
                    binding: Code::atom(format!("{mutability}{name}")),
                    value: Code::atom(name),
                })
            })
            .collect()
    }

    fn scoped_statements_before(&mut self, function: &PrecededFunction) -> Vec<Fragment> {
        self.locals.enter();
        let statements = self.statements_before(function);
        self.locals.leave();
        statements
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
