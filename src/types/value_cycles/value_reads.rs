use std::collections::VecDeque;
use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{ValueCycle, ValueUse};
use crate::core::{BindingId, Expr, ExprKind, Leaf};
use crate::types::graph::Definition;

pub(super) struct ValueReads {
    in_source_order: Vec<BindingId>,
    reads: FxHashMap<BindingId, Vec<ValueUse>>,
}

impl ValueReads {
    pub(super) fn among(mut definitions: Vec<&Definition>) -> Self {
        definitions.sort_by_key(|definition| definition.span);
        let in_source_order: Vec<BindingId> = definitions
            .iter()
            .map(|definition| definition.binding)
            .collect();
        let mut reads = Self {
            reads: in_source_order
                .iter()
                .map(|binding| (*binding, Vec::new()))
                .collect(),
            in_source_order,
        };
        for definition in definitions {
            reads.collect(definition.binding, definition.value);
        }
        reads
    }

    pub(super) fn cycles(&self) -> Vec<ValueCycle> {
        let mut found: FxHashSet<BindingId> = FxHashSet::default();
        let mut cycles = Vec::new();
        for start in &self.in_source_order {
            if !found.contains(start)
                && let Some(cycle) = self.shortest_cycle_from(*start)
            {
                found.extend(cycle.members());
                cycles.push(cycle);
            }
        }
        cycles
    }

    fn collect(&mut self, user: BindingId, value: &Expr) {
        match value.kind() {
            ExprKind::Fn(_) => {}
            ExprKind::Leaf(Leaf::Var(used)) if self.reads.contains_key(used) => {
                let read = ValueUse {
                    user,
                    used: *used,
                    span: value.span(),
                };
                self.reads.entry(user).or_default().push(read);
            }
            _ => value
                .children()
                .into_iter()
                .for_each(|child| self.collect(user, child)),
        }
    }

    fn shortest_cycle_from(&self, start: BindingId) -> Option<ValueCycle> {
        let mut first_reads: FxHashMap<BindingId, ValueUse> = FxHashMap::default();
        let mut waiting = VecDeque::from([start]);
        while let Some(user) = waiting.pop_front() {
            for read in &self.reads[&user] {
                if let Entry::Vacant(unread) = first_reads.entry(read.used) {
                    unread.insert(*read);
                    waiting.push_back(read.used);
                }
            }
        }
        Self::cycle_back_to(start, &first_reads)
    }

    fn cycle_back_to(
        start: BindingId,
        first_reads: &FxHashMap<BindingId, ValueUse>,
    ) -> Option<ValueCycle> {
        let mut read = *first_reads.get(&start)?;
        let mut path = vec![read];
        while read.user != start {
            read = first_reads[&read.user];
            path.push(read);
        }
        path.reverse();
        Some(ValueCycle::new(path))
    }
}
