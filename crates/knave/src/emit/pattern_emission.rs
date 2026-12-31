use super::fragment::{Code, Fragment};
use super::template::LetStatement;

pub(super) use self::prologue::Prologue;

mod prologue;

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
