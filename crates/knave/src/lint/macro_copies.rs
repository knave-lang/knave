use rustc_hash::{FxHashMap, FxHashSet};

use super::module_expressions::ModuleExpressions;
use crate::core::CoreModule;
use crate::source::Span;

pub struct MacroCopies {
    counts: FxHashMap<Span, usize>,
}

impl MacroCopies {
    pub fn of(module: &CoreModule, places: &FxHashSet<Span>) -> Self {
        let mut counts = FxHashMap::default();
        for visited in ModuleExpressions::of(module) {
            let place = visited.expr.span();
            if visited.parent != Some(place) && places.contains(&place) {
                *counts.entry(place).or_insert(0) += 1;
            }
        }
        Self { counts }
    }

    pub fn count(&self, place: Span) -> usize {
        self.counts.get(&place).copied().unwrap_or(0)
    }
}
