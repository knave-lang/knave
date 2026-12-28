use super::fragment::{Code, Fragment};
use super::let_statement::LetStatement;
use super::prologue::Prologue;

pub(super) struct PatternEmission {
    pub code: Code,
    pub guards: Vec<Code>,
    pub prologue: Vec<Prologue>,
}

impl PatternEmission {
    pub(super) fn bound_to(self, value: Code) -> (Vec<Fragment>, Vec<Prologue>) {
        let statement = LetStatement::new(self.code.text(), value);
        (statement.fragments(), self.prologue)
    }
}
