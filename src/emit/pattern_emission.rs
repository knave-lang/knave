use super::fragment::{Code, Fragment};
use super::preceded_code::PrecededCode;
use super::prologue::Prologue;

pub(super) struct PatternEmission {
    pub code: Code,
    pub guards: Vec<Code>,
    pub prologue: Vec<Prologue>,
}

impl PatternEmission {
    pub(super) fn bound_to(self, value: PrecededCode) -> (Vec<Fragment>, Vec<Prologue>) {
        (value.bind(&self.code.text()), self.prologue)
    }
}
