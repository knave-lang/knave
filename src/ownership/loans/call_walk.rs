use super::argument_passing::Passing;
use super::argument_stores::ArgumentStore;
use super::argument_values::ArgumentValues;
use super::call_site::CallSite;
use super::drop_scopes::EndedScopes;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::value_write::ValueWrite;
use super::walked::Walked;

pub struct CallWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    site: CallSite<'w>,
    stores: Vec<ArgumentStore>,
    next_turn: Option<Vec<usize>>,
}

impl<'c, 'w> CallWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, site: CallSite<'w>) -> Self {
        Self {
            walk,
            site,
            stores: Vec::new(),
            next_turn: None,
        }
    }

    pub fn storing(self, stores: Vec<ArgumentStore>) -> Self {
        Self { stores, ..self }
    }

    pub fn starting(self, next_turn: Option<Vec<usize>>) -> Self {
        Self { next_turn, ..self }
    }

    pub fn walk(mut self, at: PointId) -> Walked {
        let rules = self.walk.rules();
        let (called, passed) = self.passed(at);
        self.store(&passed, called.end);
        self.start_next_turn(&passed, called.end);
        if rules.traced().ties.may_return_from(self.site.call()) {
            Walked::holding(called.end, self.site.result_holdings(called.held, passed))
        } else {
            Walked::at(self.walk.builder().join(&[]))
        }
    }

    pub fn passed(&mut self, at: PointId) -> (Walked, Vec<PassedHoldings>) {
        let rules = self.walk.rules();
        let called = self.walk.expr(self.site.call().callee, at);
        let passings = self
            .site
            .call()
            .arguments
            .iter()
            .enumerate()
            .map(|(position, argument)| {
                <dyn Passing>::of(argument, self.site.parameter(position), rules)
            })
            .collect();
        let values = ArgumentValues::new(
            self.site.call().arguments,
            passings,
            rules.stored_references(),
        )
        .deferring(rules.drops().calls().deferred_by(self.site.call().callee));
        let evaluated = values.evaluate(self.walk, called.end);
        let point = self.walk.builder().join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, self.walk.builder(), point);
        (Walked::holding(point, called.held), passed)
    }

    fn start_next_turn(&mut self, passed: &[PassedHoldings], at: PointId) {
        if let Some(values) = &self.next_turn {
            let carried = (values.iter())
                .map(|value| passed[*value].all())
                .fold(Holdings::default(), Holdings::merged);
            let ended = Walked::holding(at, carried);
            self.walk
                .builder()
                .scopes()
                .end_open(EndedScopes::Every, &ended);
        }
    }

    fn store(&mut self, passed: &[PassedHoldings], at: PointId) {
        for store in &self.stores {
            let write = ValueWrite {
                binding: store.target,
                held: store.part.taken_from(passed[store.value].all()),
                extent: store.extent,
            };
            self.walk.builder().lender(at).write(write);
        }
    }
}
