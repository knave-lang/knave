use std::slice;

use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::expression_walk::ExpressionWalk;
use super::point_id::PointId;
use super::replaced_local::ReplacedLocal;
use super::value_write::ValueWrite;
use super::walked::Walked;

pub struct ReplacementWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    replaced: ReplacedLocal<'w>,
}

impl<'c, 'w> ReplacementWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, replaced: ReplacedLocal<'w>) -> Self {
        Self { walk, replaced }
    }

    pub fn walk(mut self, at: PointId) -> Walked {
        let rules = self.walk.rules();
        let value = self.replaced.value();
        let passing = <dyn Passing>::of(value, Some(self.replaced.ty()), rules);
        let values = ArgumentValues::new(
            slice::from_ref(value),
            vec![passing],
            rules.stored_references(),
        );
        let evaluated = values.evaluate(self.walk, at);
        let point = self.old_value_dropped(evaluated.end);
        let mut lender = self.walk.builder().lender(point);
        if let Some(place) = self.replaced.place() {
            lender.change(place, self.replaced.span());
        }
        for passed in values.pass(evaluated.held, &mut lender) {
            self.walk.builder().replace(ValueWrite {
                point,
                binding: self.replaced.binding(),
                held: passed.all(),
            });
        }
        Walked::at(point)
    }

    fn old_value_dropped(&mut self, at: PointId) -> PointId {
        let holding = self.walk.rules().borrow_holding_types();
        let builder = self.walk.builder();
        if holding.are_read_by_the_drop_of(self.replaced.ty()) {
            builder.read(at, self.replaced.binding(), self.replaced.span())
        } else {
            builder.join(&[at])
        }
    }
}
