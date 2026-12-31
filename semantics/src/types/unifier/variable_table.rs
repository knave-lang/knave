use super::literal_demand::LiteralDemand;
use super::variable_state::VariableState;
use crate::types::literal_kind::LiteralKind;
use crate::types::ty::{Type, TypeVar};

#[derive(Default)]
pub(in crate::types) struct VariableTable {
    states: Vec<VariableState>,
}

impl VariableTable {
    pub(in crate::types) fn fresh(&mut self) -> Type {
        self.add(VariableState::default())
    }

    pub(in crate::types) fn fresh_literal(&mut self, kind: LiteralKind) -> Type {
        self.add(VariableState {
            literal: LiteralDemand::Literal(kind),
            ..VariableState::default()
        })
    }

    pub(in crate::types) fn state_mut(&mut self, var: TypeVar) -> &mut VariableState {
        &mut self.states[var.index()]
    }

    pub(super) fn state(&self, var: TypeVar) -> &VariableState {
        &self.states[var.index()]
    }

    pub(super) fn states(&self) -> impl Iterator<Item = (TypeVar, &VariableState)> {
        let states = self.states.iter().enumerate();
        states.map(|(index, state)| (TypeVar::new(index), state))
    }

    fn add(&mut self, state: VariableState) -> Type {
        let var = TypeVar::new(self.states.len());
        self.states.push(state);
        Type::Var(var)
    }
}
