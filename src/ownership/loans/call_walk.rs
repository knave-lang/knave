use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::call_parts::CallParts;
use super::call_site::CallSite;
use super::declared_parts::DeclaredParts;
use super::drop_scope::ScopeStart;
use super::expression_walk::ExpressionWalk;
use super::holdings::{HeldByName, Holdings};
use super::item_sources::ItemSources;
use super::kept_captures::KeptCaptures;
use super::lent_temporaries::LentTemporaries;
use super::loan_place::LoanPlace;
use super::overwrite::Overwrite;
use super::part_moves::PartMoves;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::result_spans::ResultSpans;
use super::stored_holdings::StoredHoldings;
use super::walked::Walked;
use crate::types::{Type, TypedExpr};

pub struct CallWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    site: CallSite<'w>,
    replaced: Option<&'w TypedExpr>,
}

impl<'c, 'w> CallWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, site: CallSite<'w>) -> Self {
        Self {
            walk,
            site,
            replaced: None,
        }
    }

    pub fn replacing(self, replaced: Option<&'w TypedExpr>) -> Self {
        Self { replaced, ..self }
    }

    pub fn walk(mut self, at: PointId) -> Walked {
        let (called, mut passed) = self.passed(at);
        let holding = self.walk.rules().borrow_holding_types();
        if !holding.include_the_result_of(self.site.callee()) {
            self.write(&passed, called.end);
            return Walked::at(called.end);
        }
        self.lend_temporaries(&mut passed, called.end);
        self.write(&passed, called.end);
        self.set_what_only_computes_apart(&mut passed, called.end);
        Walked::holding(called.end, self.held_by_the_result(called.held, passed))
    }

    fn write(&mut self, passed: &[PassedHoldings], point: PointId) {
        self.store(passed);
        self.overwrite(passed, point);
    }

    fn held_by_the_result(&self, called: Holdings, passed: Vec<PassedHoldings>) -> Holdings {
        match CallParts::told_apart(&self.site, self.walk) {
            Some(parts) => {
                let spread = called.moved(&PartMoves::spread());
                (self.site)
                    .result_holdings(spread, passed, |position| parts.moves_to_result(position))
            }
            None => (self.site).result_holdings(called, passed, |_| PartMoves::unchanged()),
        }
    }

    pub fn passed(&mut self, at: PointId) -> (Walked, Vec<PassedHoldings>) {
        let rules = self.walk.rules();
        let called = self.walk.expr(self.site.callee(), at);
        let passings = self
            .site
            .arguments()
            .iter()
            .enumerate()
            .map(|(position, argument)| {
                <dyn Passing>::of(argument, self.site.parameter(position), rules)
            })
            .collect();
        let values =
            ArgumentValues::new(self.site.arguments(), passings, rules.stored_references());
        let start = self.walk.builder().scopes().start();
        let evaluated = values.evaluate(self.walk, called.end);
        self.pass_results_whole(start);
        let point = self.walk.builder().join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, &mut self.walk.builder().lender(point));
        (Walked::holding(point, called.held), passed)
    }

    fn pass_results_whole(&mut self, start: ScopeStart) {
        if self.walk.builder().scopes().outlived().ends.len() == start.ends {
            return;
        }
        let ties = self.walk.rules().ties();
        for (position, argument) in self.site.arguments().iter().enumerate() {
            if !ties.reborrows(self.site.callee(), position) {
                let results = ResultSpans::of(&argument.value);
                self.pass_whole(start, &results);
            }
        }
    }

    fn pass_whole(&mut self, start: ScopeStart, results: &ResultSpans) {
        let mut scopes = self.walk.builder().scopes();
        (scopes.outlived().ends[start.ends..].iter_mut())
            .filter_map(|end| end.yielded.as_mut())
            .filter(|yielded| results.contain(yielded.written_at))
            .for_each(|yielded| yielded.call = yielded.call.passed_whole());
    }

    fn lend_temporaries(&mut self, passed: &mut [PassedHoldings], point: PointId) {
        let rules = self.walk.rules();
        if let [only] = self.site.arguments()
            && !rules.borrow_holding_types().is_collected(&only.value)
        {
            return;
        }
        let temporaries = LentTemporaries::from(rules);
        for (passed, argument) in passed.iter_mut().zip(self.site.arguments()) {
            let lent = (temporaries.lent_by(argument))
                .and_then(|temporary| self.site.lent_to_the_result(temporary, rules));
            if let Some(temporary) = lent {
                passed.lend(self.walk.builder().lender(point).lend_temporary(temporary));
            }
        }
    }

    fn set_what_only_computes_apart(&mut self, passed: &mut [PassedHoldings], point: PointId) {
        let Some(sources) = ItemSources::of_an_iterator_from(self.site.callee(), self.walk) else {
            return;
        };
        let roots = sources.of_arguments(self.site.arguments());
        for ((passed, argument), items) in passed.iter_mut().zip(self.site.arguments()).zip(roots) {
            if let Some(items) = items {
                let held = self.held_behind_a_name(&argument.value, passed.all().into_owned());
                let lender = self.walk.builder().lender(point);
                *passed = PassedHoldings::kept(lender.made_into_items(&held, &items));
            }
        }
    }

    fn held_behind_a_name(&self, closure: &TypedExpr, held: Holdings) -> Holdings {
        match self.walk.named_closure(closure) {
            Some(named) => Holdings::from(HeldByName {
                name: named.binding,
                named: &named.held,
                held,
            }),
            None => held,
        }
    }

    fn store(&mut self, passed: &[PassedHoldings]) {
        if passed.iter().all(PassedHoldings::holds_nothing) {
            return;
        }
        let ties = self.walk.rules().ties();
        for store in ties.stores(self.site.callee()) {
            let target = &self.site.arguments()[store.target].value;
            let value = &self.site.arguments()[store.value].value;
            let kept = self.kept_by_a_store(&target.ty, &value.ty);
            if let Some(place) = LoanPlace::of(target) {
                let moves = CallParts::told_apart(&self.site, self.walk)
                    .map_or_else(PartMoves::unchanged, |parts| {
                        parts.moves_to_target(store.value, store.target)
                    });
                let moves = DeclaredParts::from(self.walk.rules())
                    .written_along(target)
                    .after(&moves);
                self.walk
                    .builder()
                    .scopes()
                    .outlived()
                    .stored
                    .push(StoredHoldings {
                        target: place.root(),
                        held: passed[store.value]
                            .all()
                            .into_owned()
                            .narrowed(kept)
                            .moved(&moves),
                        written_at: value.span,
                    });
            }
        }
    }

    fn kept_by_a_store(&self, target: &Type, value: &Type) -> KeptCaptures {
        let holding = self.walk.rules().borrow_holding_types();
        if holding.is_iterator(value) && !target.contains(value) {
            KeptCaptures::Items
        } else {
            KeptCaptures::All
        }
    }

    fn overwrite(&mut self, passed: &[PassedHoldings], point: PointId) {
        let Some((replaced, target)) =
            (self.replaced).and_then(|replaced| Some((replaced, LoanPlace::of(replaced)?.root())))
        else {
            return;
        };
        let held = (passed.iter().skip(1))
            .map(|passed| passed.all().into_owned())
            .fold(Holdings::default(), Holdings::merged);
        let scopes = &mut self.walk.builder().scopes();
        scopes.outlived().overwritten.push(Overwrite {
            target,
            written_at: replaced.span,
            point,
            held,
        });
    }
}
