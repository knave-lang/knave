pub(super) mod attached_subjects;
pub(super) mod definition_reach;
pub(super) mod evaluated_forms;
pub(super) mod kept_forms;
pub(super) mod reach_record;
pub(super) mod recorded_inputs;
pub(super) mod set_aside_forms;
pub(super) mod written_notes;
pub(super) mod written_symbols;

use evaluated_forms::EvaluatedForms;
use kept_forms::KeptForms;
use reach_record::ReachRecord;
use recorded_inputs::RecordedInputs;
use set_aside_forms::SetAsideForms;
use written_notes::WrittenNotes;

#[derive(Default)]
pub(super) struct FormRecords {
    pub(super) evaluated: EvaluatedForms,
    pub(super) inputs: RecordedInputs,
    pub(super) reach: ReachRecord,
    pub(super) set_aside: SetAsideForms,
    pub(super) notes: WrittenNotes,
    pub(super) forms: KeptForms,
}
