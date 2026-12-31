use crate::expand::evaluated_forms::EvaluatedForms;
use crate::expand::recorded_inputs::RecordedInputs;

#[derive(Default)]
pub(in crate::expand) struct SessionRecords {
    pub(in crate::expand) inputs: RecordedInputs,
    pub(in crate::expand) evaluated: EvaluatedForms,
}
