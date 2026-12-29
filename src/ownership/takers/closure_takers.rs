use rustc_hash::FxHashSet;

use super::taker_walk::TakerWalk;
use crate::core::BindingId;
use crate::ownership::carried_closures::CarriedClosures;
use crate::ownership::kept_passes::KeptPasses;
use crate::ownership::subtree::Subtree;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedModule};

#[derive(Default)]
pub(in crate::ownership) struct ClosureTakers {
    definitions: FxHashSet<BindingId>,
    taken: FxHashSet<BindingId>,
}

impl ClosureTakers {
    pub(in crate::ownership) fn of(modules: &[TypedModule]) -> Self {
        let mut takers = Self::default();
        for definition in modules.iter().flat_map(|module| &module.definitions) {
            takers.add(definition);
        }
        takers
    }

    fn add(&mut self, definition: &TypedDefinition) {
        let expressions = Subtree::of(&definition.value).into_iter();
        let lambdas = expressions.filter_map(|expr| match &expr.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        });
        for closure in lambdas.flat_map(|lambda| Self::closures_taken_by(lambda)) {
            self.taken.insert(closure);
            self.definitions.insert(definition.binding);
        }
    }

    pub(in crate::ownership) fn walks_in<'e>(
        &'e self,
        modules: &'e [TypedModule],
        carried: &CarriedClosures,
    ) -> Vec<TakerWalk<'e>> {
        let mut walks = Vec::new();
        (modules.iter().flat_map(|module| &module.definitions))
            .filter(|definition| self.definitions.contains(&definition.binding))
            .for_each(|definition| self.collect_walks(&definition.value, carried, &mut walks));
        walks
    }

    pub(in crate::ownership) fn taken(&self) -> impl Iterator<Item = BindingId> {
        self.taken.iter().copied()
    }

    pub(in crate::ownership) fn closures_taken_by(
        lambda: &TypedLambda,
    ) -> impl Iterator<Item = BindingId> {
        (lambda.params.iter())
            .filter(|param| param.ty.holds_function())
            .map(|param| param.binding)
    }

    fn collect_walks<'e>(
        &'e self,
        expr: &'e TypedExpr,
        carried: &CarriedClosures,
        walks: &mut Vec<TakerWalk<'e>>,
    ) {
        if let TypedExprKind::Fn(lambda) = &expr.kind
            && Self::closures_taken_by(lambda).next().is_some()
        {
            let walk = TakerWalk::new(lambda, self.kept_passes(lambda, carried));
            let settles_nested_takers = walk.settles_nested_takers();
            walks.push(walk);
            if settles_nested_takers {
                return;
            }
        }
        for child in expr.children() {
            self.collect_walks(child, carried, walks);
        }
    }

    fn kept_passes(&self, lambda: &TypedLambda, carried: &CarriedClosures) -> KeptPasses<'_> {
        if Self::closures_taken_by(lambda).any(|closure| carried.is_taken_by_a_function(closure)) {
            KeptPasses::OfAnyKind
        } else {
            KeptPasses::LimitedFor(&self.taken)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ClosureTakers;
    use crate::ownership::kind_sources::KindSources;
    use crate::ownership::lambda_source::LambdaSource;

    struct TakersFixture {
        source: LambdaSource,
    }

    impl TakersFixture {
        const NESTED_TAKERS: &str = "
            (defn run (action)
              (local outer (fn (first)
                (local inner (fn (second) (second) (second)))
                (inner (fn () (first)))))
              (outer (fn () (action))))
            (defn main () (run (fn () (println 1))))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::NESTED_TAKERS),
            }
        }

        fn is_walked_alone(&self, name: &str) -> bool {
            let program = self.source.program();
            let sources = KindSources::of(program, &program.modules);
            let takers = ClosureTakers::of(&program.modules);
            let lambda = self.source.lambda(name);
            let walks = takers.walks_in(&program.modules, sources.passes.carried());
            (walks.iter()).any(|walk| std::ptr::eq(walk.root(), lambda))
        }
    }

    #[test]
    fn the_outermost_taker_inside_a_function_has_a_walk_of_its_own() {
        assert!(TakersFixture::new().is_walked_alone("outer"));
    }

    #[test]
    fn a_taker_inside_another_closure_shares_the_walk_of_that_closure() {
        assert!(!TakersFixture::new().is_walked_alone("inner"));
    }
}
