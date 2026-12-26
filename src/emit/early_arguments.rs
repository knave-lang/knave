use super::argument_list::ArgumentList;
use super::argument_scope::ArgumentScope;
use super::fragment::{Code, Fragment};
use super::lending_arguments::LendingArguments;
use super::placed_arguments::PlacedArguments;
use super::preceded_code::PrecededCode;
use crate::types::TypedProgram;

pub(super) struct EarlyArguments {
    positions: Vec<usize>,
    scope: ArgumentScope,
}

impl EarlyArguments {
    pub(super) fn of(
        program: &TypedProgram,
        placed: &PlacedArguments,
        last_conflict: Option<usize>,
    ) -> Option<Self> {
        let last = placed.last_reader().max(last_conflict)?;
        let movable = placed.movable();
        let conflicting: Vec<usize> = movable.iter().filter(|at| **at <= last).copied().collect();
        let lending = LendingArguments::new(program, placed);
        Some(if lending.need_a_match(&conflicting, &movable) {
            Self::new(movable, ArgumentScope::Match)
        } else {
            Self::new(conflicting, ArgumentScope::Block)
        })
    }

    fn new(positions: Vec<usize>, scope: ArgumentScope) -> Self {
        Self { positions, scope }
    }

    pub(super) fn scope_of(&self, position: usize) -> Option<ArgumentScope> {
        self.positions.contains(&position).then_some(self.scope)
    }

    pub(super) fn before(&self, call: Code, bindings: Vec<(String, PrecededCode)>) -> Code {
        match self.scope {
            ArgumentScope::Block => Self::in_a_block(call, bindings),
            ArgumentScope::Match => Self::in_a_match(call, bindings),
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
