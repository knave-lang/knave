use rustc_hash::FxHashSet;

use super::binder_sources::BinderSources;
use crate::core::BindingId;
use crate::ownership::regions::KeepingTypes;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub(super) struct LentRoots<'c, 'p> {
    ties: &'c ResultTies<'p>,
    sources: BinderSources<'p>,
}

impl<'c, 'p> LentRoots<'c, 'p> {
    pub(super) fn within(definition: &'p TypedDefinition, ties: &'c ResultTies<'p>) -> Self {
        Self {
            ties,
            sources: BinderSources::within(definition),
        }
    }

    pub(super) fn sources(&self) -> &BinderSources<'p> {
        &self.sources
    }

    pub(super) fn of(&self, argument: &'p TypedExpr) -> FxHashSet<BindingId> {
        let mut reached = self.owners_of(argument);
        reached.retain(|binding| !self.sources.include(*binding));
        reached
    }

    pub(super) fn owners_of(&self, argument: &'p TypedExpr) -> FxHashSet<BindingId> {
        let mut owners = FxHashSet::default();
        let mut reached = FxHashSet::default();
        let mut pending = vec![argument];
        while let Some(expr) = pending.pop() {
            match &expr.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                    if !self.sources.include(*binding) || !self.ties.keep_a_borrow(&expr.ty) {
                        owners.insert(*binding);
                    }
                    if reached.insert(*binding) {
                        pending.extend(self.sources.of(*binding));
                    }
                }
                _ => pending.extend(self.lenders_of(expr)),
            }
        }
        owners
    }

    fn lenders_of(&self, expr: &'p TypedExpr) -> Vec<&'p TypedExpr> {
        match &expr.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
            | TypedExprKind::Borrow(_, owner)
            | TypedExprKind::Deref(owner) => vec![owner],
            TypedExprKind::Fn(_) => Vec::new(),
            TypedExprKind::Control(control) => control.tails(),
            _ => (expr.children().into_iter())
                .filter(|child| self.ties.keep_a_borrow(&child.ty))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::LentRoots;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::result_ties::ResultTies;

    #[test]
    fn an_owned_local_owns_what_it_lends() {
        let source = LambdaSource::new(
            "(defn main ()\n  (local kept (vec 1))\n  (local own (clone kept))\n  (local lent (ref own))\n  (println (len lent)))",
        );
        let ties = ResultTies::new(source.program());
        let definition = (source.program().modules.iter())
            .filter(|module| module.id == source.program().entry)
            .find_map(|module| module.definitions.first())
            .expect("the source defines `main`");
        let owners = LentRoots::within(definition, &ties).owners_of(source.bound("lent"));
        assert_eq!(source.names(&owners), FxHashSet::from_iter(["own"]));
    }
}
