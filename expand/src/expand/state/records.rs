use crate::expand::form_records::evaluated_forms::EvaluatedForms;
use crate::expand::form_records::failed_form::FailedForms;
use crate::expand::form_records::reach_record::ReachRecord;
use crate::expand::form_records::recorded_inputs::RecordedInputs;
use crate::expand::form_records::set_aside_forms::SetAsideForms;
use crate::expand::form_records::undefining_forms::UndefiningForms;
use crate::expand::form_records::written_notes::WrittenNotes;

#[derive(Default)]
pub(in crate::expand) struct SessionRecords {
    pub(in crate::expand) evaluated: EvaluatedForms,
    pub(in crate::expand) failed: FailedForms,
    pub(in crate::expand) inputs: RecordedInputs,
    pub(in crate::expand) reach: ReachRecord,
    pub(in crate::expand) set_aside: SetAsideForms,
    pub(in crate::expand) undefining: UndefiningForms,
    pub(in crate::expand) notes: WrittenNotes,
}
