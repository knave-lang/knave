use rustc_hash::FxHashMap;

use crate::core::{CoreModule, Expr};
use crate::source::Span;

pub struct MacroCopies {
    counts: FxHashMap<Span, usize>,
}

impl MacroCopies {
    pub fn of(module: &CoreModule, places: &FxHashMap<Span, usize>) -> Self {
        let mut counts = FxHashMap::default();
        let definitions = module.definitions();
        let mut pending: Vec<(&Expr, Option<Span>)> = definitions
            .map(|(_, value)| (value.as_ref(), None))
            .collect();
        while let Some((expr, parent)) = pending.pop() {
            let place = expr.span();
            if parent != Some(place) && places.contains_key(&place) {
                *counts.entry(place).or_insert(0) += 1;
            }
            let children = expr.children().into_iter();
            pending.extend(children.map(|child| (child, Some(place))));
        }
        Self { counts }
    }

    pub fn count(&self, place: Span) -> usize {
        self.counts.get(&place).copied().unwrap_or(0)
    }
}
