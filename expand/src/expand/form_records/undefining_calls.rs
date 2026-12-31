use crate::expand::budget_arena::BudgetId;
use crate::reader::{Form, Symbol};

#[derive(Default)]
pub(in crate::expand) struct UndefiningCalls {
    calls: Vec<UndefiningCall>,
}

pub(in crate::expand) struct UndefiningCall {
    pub(in crate::expand) head: Option<Symbol>,
    pub(in crate::expand) caller: BudgetId,
}

impl UndefiningCalls {
    pub(in crate::expand) fn add(&mut self, form: &Form, caller: BudgetId) {
        if let Some(head) = form.as_list().and_then(<[Form]>::first) {
            let head = head.as_symbol().cloned();
            self.calls.push(UndefiningCall { head, caller });
        }
    }
}

impl IntoIterator for UndefiningCalls {
    type Item = UndefiningCall;
    type IntoIter = std::vec::IntoIter<UndefiningCall>;

    fn into_iter(self) -> Self::IntoIter {
        self.calls.into_iter()
    }
}
