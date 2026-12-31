use super::fragment::Code;
use super::pattern_emission::Prologue;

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

    pub(super) fn compared(guard: String, binding: String, comparison: String) -> Self {
        Self {
            guard: Code::atom(guard),
            binding: Code::atom(binding),
            destructure: Code::atom("_"),
            guards: vec![Code::atom(comparison)],
            prologue: Vec::new(),
        }
    }

    pub(super) fn bound(name: Code) -> Self {
        Self {
            guard: Code::atom("_"),
            ..Self::plain(name)
        }
    }
}
