use rustc_hash::FxHashMap;

use super::effect_free_values::EffectFreeValues;
use super::macro_copies::MacroCopies;
use crate::core::{Block, BodyItem, Control, CoreModule, Expr, ExprKind};
use crate::source::Span;

pub struct DiscardedValues<'v, 'p> {
    values: &'v EffectFreeValues<'p>,
    drops: FxHashMap<Span, usize>,
}

impl<'v, 'p> DiscardedValues<'v, 'p> {
    pub fn new(values: &'v EffectFreeValues<'p>) -> Self {
        Self {
            values,
            drops: FxHashMap::default(),
        }
    }

    pub fn visit(&mut self, expr: &Expr) {
        match expr.kind() {
            ExprKind::Fn(lambda) => self.visit_body(&lambda.body, expr.span()),
            ExprKind::Control(Control::Block(block)) => self.visit_body(block, expr.span()),
            ExprKind::Control(Control::Match(_, arms)) => {
                for arm in arms {
                    self.visit_body(&arm.body, arm.span);
                }
            }
            _ => {}
        }
    }

    pub fn dropped_in_every_copy(self, module: &CoreModule) -> Vec<Span> {
        if self.drops.is_empty() {
            return Vec::new();
        }
        let places = self.drops.keys().copied().collect();
        let copies = MacroCopies::of(module, &places);
        let dropped = self.drops.into_iter();
        dropped
            .filter(|(place, drops)| copies.count(*place) == *drops)
            .map(|(place, _)| place)
            .collect()
    }

    fn visit_body(&mut self, body: &Block, enclosing: Span) {
        let Some((_result, earlier)) = body.items.split_last() else {
            return;
        };
        for item in earlier {
            self.visit_discarded(item, enclosing);
        }
    }

    fn visit_discarded(&mut self, item: &BodyItem, enclosing: Span) {
        let BodyItem::Expr(value) = item else {
            return;
        };
        if let ExprKind::Control(Control::Block(block)) = value.kind() {
            if let Some(result) = block.items.last() {
                self.visit_discarded(result, value.span());
            }
        } else if !Self::shares_macro_call(value, enclosing)
            && self.values.drops_without_effect(value)
        {
            *self.drops.entry(value.span()).or_insert(0) += 1;
        }
    }

    fn shares_macro_call(value: &Expr, enclosing: Span) -> bool {
        value.span() == enclosing
    }
}
