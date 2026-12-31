use super::call_target::CallTarget;
use super::callee_scheme::CalleeScheme;
use super::function_slots::FunctionSlots;
use super::slot::Slot;

pub struct FunctionValue<'t> {
    scheme: CalleeScheme<'t>,
    value: Slot,
    receivers: usize,
    writing: ParameterWriting,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ParameterWriting {
    Signature,
    Binders,
}

impl<'t> FunctionValue<'t> {
    pub fn new(scheme: CalleeScheme<'t>, value: Slot) -> Self {
        Self {
            scheme,
            value,
            receivers: 0,
            writing: ParameterWriting::Signature,
        }
    }

    pub fn of_a_closure(scheme: CalleeScheme<'t>, value: Slot) -> Self {
        Self {
            writing: ParameterWriting::Binders,
            ..Self::new(scheme, value)
        }
    }

    pub fn beside_a_receiver(self) -> Self {
        Self {
            receivers: 1,
            ..self
        }
    }
}

impl<'t> CallTarget<'t> for FunctionValue<'t> {
    fn scheme(&self) -> &CalleeScheme<'t> {
        &self.scheme
    }

    fn parameter(&self, index: usize) -> Option<Slot> {
        (index >= self.receivers).then(|| self.value.nested(&FunctionSlots::parameter_path(index)))
    }

    fn writes_text_at(&self, _index: usize) -> bool {
        self.writing == ParameterWriting::Signature
    }

    fn result(&self) -> Option<Slot> {
        Some(self.value.nested(&FunctionSlots::result_path()))
    }
}
