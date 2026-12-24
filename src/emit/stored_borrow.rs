use super::borrow_reach::BorrowReach;
use super::bound_names::BoundNames;
use super::call_stores::CallStores;
use super::owner_rules::OwnerRules;
use super::path_step::PathStep;
use super::store_target::StoreTarget;
use crate::ownership::CarriedType;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct StoredBorrow<'r, 'p> {
    rules: &'r OwnerRules<'p>,
    names: BoundNames<'r, 'p>,
}

impl<'r, 'p> StoredBorrow<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>, names: BoundNames<'r, 'p>) -> Self {
        Self { rules, names }
    }

    pub fn outlasts_its_statement(
        self,
        path: &[&TypedExpr],
        start: usize,
        carried: &CarriedType,
    ) -> bool {
        let Some((call, position)) = PathStep::first_of(&path[start..]).passed_argument() else {
            return false;
        };
        let statement = path[Self::statement_start(path, start)];
        let targets = CallStores::new(self.rules).targets_of(call, position, carried.clone());
        (targets.into_iter())
            .filter(|target| target.is_kept_after(self.rules, statement))
            .any(|target| !self.stays_inside(target, &path[..=start]))
    }

    fn statement_start(path: &[&TypedExpr], start: usize) -> usize {
        let starts = |index: &usize| PathStep::first_of(&path[*index - 1..]).starts_a_statement();
        (1..=start).rev().find(starts).unwrap_or(0)
    }

    fn stays_inside(self, target: StoreTarget<'_>, path: &[&TypedExpr]) -> bool {
        let StoreTarget::Local(local, _) = target else {
            return false;
        };
        let mut blocks = path
            .windows(2)
            .filter_map(|step| PathStep::first_of(step).block());
        self.names.are_private_with(local)
            || blocks.any(|block| BorrowReach::of(self.rules, block).is_private(local))
    }
}
