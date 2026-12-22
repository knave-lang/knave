use rustc_hash::FxHashMap;

use super::graph::Definition;
use crate::core::{BindingId, ExprKind, Lambda};

#[derive(Default)]
pub(super) struct AliasParameters {
    binders: FxHashMap<BindingId, Vec<BindingId>>,
}

impl AliasParameters {
    pub(super) fn record(&mut self, alias: BindingId, function: &Lambda) {
        let binders = function.params.iter().map(|param| param.binding).collect();
        self.binders.insert(alias, binders);
    }

    pub(super) fn of(&self, alias: BindingId) -> &[BindingId] {
        self.binders.get(&alias).map_or(&[], Vec::as_slice)
    }

    pub(super) fn count_of(&self, definition: &Definition) -> Option<usize> {
        match definition.value.kind() {
            ExprKind::Fn(lambda) => Some(lambda.params.len()),
            _ => self.binders.get(&definition.binding).map(Vec::len),
        }
    }
}
