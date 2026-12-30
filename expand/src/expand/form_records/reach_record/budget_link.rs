use crate::expand::budget_arena::BudgetId;

pub(super) struct BudgetLink {
    pub(super) user: BudgetId,
    pub(super) giver: BudgetId,
}

impl BudgetLink {
    pub(super) fn from_each(users: &[BudgetId], giver: BudgetId) -> Vec<Self> {
        let users = users.iter().copied();
        users.map(|user| Self { user, giver }).collect()
    }

    pub(super) fn to_each(user: BudgetId, givers: impl IntoIterator<Item = BudgetId>) -> Vec<Self> {
        let givers = givers.into_iter();
        givers.map(|giver| Self { user, giver }).collect()
    }
}
