use super::early_step::EarlyStep;
use crate::emit::argument_list::ArgumentList;
use crate::emit::argument_scope::ArgumentScope;
use crate::emit::call_arguments::CallArguments;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::function_holder::FunctionHolder;
use crate::types::{PassedCall, TypedArgument};

pub(super) struct BoundArgument<'e> {
    position: usize,
    argument: &'e TypedArgument,
    name: String,
    holder_type: Option<String>,
}

impl<'e> BoundArgument<'e> {
    const TEMPORARY: &'static str = "call_argument";
    const TYPED_VALUE: &'static str = "std::convert::identity";

    pub(super) fn at(
        position: usize,
        call: PassedCall<'e>,
        written: &mut dyn CallArguments,
    ) -> Self {
        let base = format!("{}_{position}", Self::TEMPORARY);
        Self {
            position,
            argument: &call.arguments[position],
            name: written.writer().temporary(&base),
            holder_type: FunctionHolder::of(call, position)
                .and_then(|holder| written.holder_type(&holder)),
        }
    }

    pub(super) fn name(&self) -> Code {
        Code::atom(self.name.clone())
    }

    pub(super) fn step(&self, scope: ArgumentScope, written: &mut dyn CallArguments) -> EarlyStep {
        match scope {
            ArgumentScope::Block => EarlyStep::Block(self.let_statement(written)),
            ArgumentScope::Match => EarlyStep::Match(vec![(self.name(), self.value(written))]),
        }
    }

    fn let_statement(&self, written: &mut dyn CallArguments) -> Vec<Fragment> {
        let (temporaries, argument) = written.writer().lifted_argument(self.argument);
        let value = written.before_the_call(self.position, &argument);
        let mut statement = vec![Fragment::Newline];
        statement.extend(temporaries.precede(value).bind(&self.binding()));
        statement
    }

    fn binding(&self) -> String {
        match &self.holder_type {
            Some(ty) => format!("{}: {ty}", self.name),
            None => self.name.clone(),
        }
    }

    fn value(&self, written: &mut dyn CallArguments) -> Code {
        let value = written.before_the_call(self.position, self.argument);
        match &self.holder_type {
            Some(ty) => ArgumentList::of(vec![value])
                .after(Code::atom(format!("{}::<{ty}>", Self::TYPED_VALUE))),
            None => value,
        }
    }
}
