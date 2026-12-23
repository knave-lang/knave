use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::call_site::CallSite;
use super::expression_walk::ExpressionWalk;
use super::item_reads::ItemReads;
use super::point_id::PointId;
use super::returned_holdings::ReturnedHoldings;
use super::walked::Walked;

pub struct CallWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    site: CallSite<'w>,
}

impl<'c, 'w> CallWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, site: CallSite<'w>) -> Self {
        Self { walk, site }
    }

    pub fn walk(self, at: PointId) -> Walked {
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
        let values = ArgumentValues::new(self.site.arguments(), passings);
        let evaluated = values.evaluate(self.walk, called.end);
        let point = self.walk.builder().join(&[evaluated.end]);
        let held = values.collapsed(evaluated.held, self.walk.builder().changes());
        let passed = values.pass(held, &mut self.walk.builder().lender(point));
        let items = self.item_reads();
        let returned = ReturnedHoldings::new(&items, self.walk.builder().changes());
        Walked::holding(
            point,
            self.site.result_holdings(called.held, passed, returned),
        )
    }

    fn item_reads(&self) -> ItemReads {
        self.site
            .item_callbacks()
            .map(|callback| self.walk.item_reads(callback))
            .fold(ItemReads::default(), ItemReads::merged)
    }
}
