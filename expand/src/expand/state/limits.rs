use crate::expand::budget_arena::BudgetArena;
use crate::expand::expansion_work::ExpansionWork;

#[derive(Default)]
pub(in crate::expand) struct ExpansionLimits {
    pub(in crate::expand) budgets: BudgetArena,
    pub(in crate::expand) work: ExpansionWork,
}
