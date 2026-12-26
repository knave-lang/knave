use super::kept_loans::KeptLoans;
use super::layer_steps::LayerSteps;
use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeldRole {
    Value,
    CallResult,
}

impl HeldRole {
    pub fn of(self, binding: BindingId) -> HeldValue {
        HeldValue {
            binding,
            role: self,
            steps: LayerSteps::NONE,
            kept: KeptLoans::ALL,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldValue {
    binding: BindingId,
    role: HeldRole,
    steps: LayerSteps,
    kept: KeptLoans,
}

impl HeldValue {
    pub fn of(binding: BindingId) -> Self {
        HeldRole::Value.of(binding)
    }

    pub fn role(&self) -> HeldRole {
        self.role
    }

    pub fn binding(&self) -> BindingId {
        self.binding
    }

    pub fn kept(&self) -> KeptLoans {
        self.kept
    }

    pub fn steps(&self) -> LayerSteps {
        self.steps
    }

    pub fn stepping(self, steps: LayerSteps) -> Self {
        Self { steps, ..self }
    }

    pub fn keeping(self, kept: KeptLoans) -> Self {
        Self { kept, ..self }
    }
}
