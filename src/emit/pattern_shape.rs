use super::fragment::Code;
use super::prologue::Prologue;

pub(super) struct PatternEmission {
    pub code: Code,
    pub guards: Vec<Code>,
    pub prologue: Vec<Prologue>,
}

pub(super) struct PatternShape {
    pub guard: Code,
    pub binding: Code,
    pub destructure: Code,
    pub guards: Vec<Code>,
    pub prologue: Vec<Prologue>,
}

impl PatternShape {
    pub(super) fn plain(code: Code) -> Self {
        Self {
            guard: code.clone(),
            binding: code.clone(),
            destructure: code,
            guards: Vec::new(),
            prologue: Vec::new(),
        }
    }
}
