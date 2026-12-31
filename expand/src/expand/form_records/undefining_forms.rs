use crate::expand::budget_arena::BudgetId;
use crate::reader::Form;

#[derive(Default)]
pub(in crate::expand) struct UndefiningForms {
    forms: Vec<UndefiningForm>,
}

pub(in crate::expand) struct UndefiningForm {
    pub(in crate::expand) expanded: Form,
    pub(in crate::expand) writer: BudgetId,
}

impl UndefiningForms {
    pub(in crate::expand) fn add(&mut self, expanded: Form, writer: BudgetId) {
        self.forms.push(UndefiningForm { expanded, writer });
    }
}

impl IntoIterator for UndefiningForms {
    type Item = UndefiningForm;
    type IntoIter = std::vec::IntoIter<UndefiningForm>;

    fn into_iter(self) -> Self::IntoIter {
        self.forms.into_iter()
    }
}
