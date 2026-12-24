use super::fragment::Code;
use crate::core::BindingId;

pub(super) enum Prologue {
    Peel {
        binding: BindingId,
        statement: String,
        expression: String,
    },
    Destructure {
        statement: String,
    },
}

impl Prologue {
    pub(super) fn statement(&self) -> &str {
        match self {
            Prologue::Peel { statement, .. } | Prologue::Destructure { statement } => statement,
        }
    }

    pub(super) fn expression_of(&self, binding: BindingId) -> Option<&str> {
        match self {
            Prologue::Peel {
                binding: peeled,
                expression,
                ..
            } if *peeled == binding => Some(expression),
            _ => None,
        }
    }
}

pub(super) struct PatternShape {
    pub(super) guard: Code,
    pub(super) binding: Code,
    pub(super) destructure: Code,
    pub(super) guards: Vec<Code>,
    pub(super) prologue: Vec<Prologue>,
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
}
