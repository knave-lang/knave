use super::argument_list::ArgumentList;
use super::argument_scope::ArgumentScope;
use super::call_arguments::CallArguments;
use super::early_arguments::EarlyArguments;
use super::fragment::{Code, Fragment};
use super::preceded_code::PrecededCode;
use crate::types::TypedArgument;

pub(super) struct ArgumentBindings {
    scope: ArgumentScope,
    bindings: Vec<(String, PrecededCode)>,
    passed: Vec<Code>,
}

impl ArgumentBindings {
    const TEMPORARY: &'static str = "call_argument";

    pub(super) fn of(
        early: &EarlyArguments,
        arguments: &[TypedArgument],
        written: &mut dyn CallArguments,
    ) -> Self {
        let mut bindings = Self {
            scope: early.scope(),
            bindings: Vec::new(),
            passed: Vec::with_capacity(arguments.len()),
        };
        for (position, argument) in arguments.iter().enumerate() {
            if early.include(position) {
                bindings.bind(position, argument, written);
            } else {
                (bindings.passed).push(written.in_the_call(position, argument));
            }
        }
        bindings
    }

    fn bind(&mut self, position: usize, argument: &TypedArgument, written: &mut dyn CallArguments) {
        let base = format!("{}_{position}", Self::TEMPORARY);
        let name = written.writer().temporary(&base);
        let value = match self.scope {
            ArgumentScope::Block => Self::with_lent_temporaries(position, argument, written),
            ArgumentScope::Match => {
                PrecededCode::plain(written.before_the_call(position, argument))
            }
        };
        self.passed.push(Code::atom(name.clone()));
        self.bindings.push((name, value));
    }

    fn with_lent_temporaries(
        position: usize,
        argument: &TypedArgument,
        written: &mut dyn CallArguments,
    ) -> PrecededCode {
        let (statements, argument) = written.writer().lifted_argument(argument);
        PrecededCode::new(statements, written.before_the_call(position, &argument))
    }

    pub(super) fn around(self, call: impl FnOnce(Vec<Code>) -> Code) -> Code {
        let call = call(self.passed);
        match self.scope {
            _ if self.bindings.is_empty() => call,
            ArgumentScope::Block => Self::in_a_block(call, self.bindings),
            ArgumentScope::Match => Self::in_a_match(call, self.bindings),
        }
    }

    fn in_a_block(call: Code, bindings: Vec<(String, PrecededCode)>) -> Code {
        let mut statements = Vec::new();
        for (name, value) in bindings {
            statements.push(Fragment::Newline);
            statements.extend(value.bind(&name));
        }
        statements.push(Fragment::Newline);
        statements.extend(call.fragments);
        Code::block(Fragment::braced(statements))
    }

    fn in_a_match(call: Code, bindings: Vec<(String, PrecededCode)>) -> Code {
        let (names, values): (Vec<Code>, Vec<Code>) = (bindings
            .into_iter()
            .map(|(name, value)| (Code::atom(name), value.into_plain_code())))
        .unzip();
        let mut arm = Self::tuple(names).fragments;
        arm.push(Fragment::Text(" => ".to_string()));
        arm.extend(call.fragments);
        let mut fragments = vec![Fragment::Text("match ".to_string())];
        fragments.extend(Self::tuple(values).fragments);
        fragments.push(Fragment::Text(" ".to_string()));
        fragments.extend(Fragment::braced_statement(arm));
        Code::block(fragments)
    }

    fn tuple(mut parts: Vec<Code>) -> Code {
        if parts.len() == 1 {
            return parts.remove(0).into_head();
        }
        ArgumentList::of(parts).after(Code::atom(""))
    }
}
