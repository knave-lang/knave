use super::evaluated_forms::EvaluatedForms;
use super::kept_forms::KeptForms;
use super::reach_record::ReachRecord;
use super::recorded_inputs::RecordedInputs;
use super::set_aside_forms::SetAsideForms;
use super::written_notes::WrittenNotes;

#[derive(Default)]
pub(super) struct FormRecords {
    pub(super) evaluated: EvaluatedForms,
    pub(super) inputs: RecordedInputs,
    pub(super) reach: ReachRecord,
    pub(super) set_aside: SetAsideForms,
    pub(super) notes: WrittenNotes,
    pub(super) forms: KeptForms,
}
