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

    pub(super) fn matches_guard(&self, expression: &str) -> Code {
        let conditions: Vec<String> = self.guards.iter().map(Code::text).collect();
        let guard = match conditions.is_empty() {
            true => self.guard.text(),
            false => format!("{} if {}", self.guard.text(), conditions.join(" && ")),
        };
        Code::atom(format!("matches!({expression}, {guard})"))
    }
}
