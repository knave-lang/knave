pub(super) mod attached_subjects;
pub(super) mod declared_name;
pub(super) mod definition_reach;
pub(super) mod evaluated_forms;
pub(super) mod failed_form;
pub(super) mod reach_record;
pub(super) mod recorded_inputs;
pub(super) mod set_aside_forms;
pub(super) mod undefining_calls;
pub(super) mod written_notes;
pub(super) mod written_symbols;

use evaluated_forms::EvaluatedForms;
use failed_form::FailedForms;
use reach_record::ReachRecord;
use recorded_inputs::RecordedInputs;
use set_aside_forms::SetAsideForms;
use undefining_calls::UndefiningCalls;
use written_notes::WrittenNotes;

#[derive(Default)]
pub(super) struct FormRecords {
    pub(super) evaluated: EvaluatedForms,
    pub(super) failed: FailedForms,
    pub(super) inputs: RecordedInputs,
    pub(super) reach: ReachRecord,
    pub(super) set_aside: SetAsideForms,
    pub(super) undefining: UndefiningCalls,
    pub(super) notes: WrittenNotes,
}
