use std::collections::VecDeque;
use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{ValueCycle, ValueUse};
use crate::core::{BindingId, Block, BodyItem, Control, Expr, ExprKind, Leaf};
use crate::types::graph::Definition;
use crate::types::strongly_connected::StronglyConnected;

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
        let cyclic = self.members_of_a_cycle();
        let mut found: FxHashSet<BindingId> = FxHashSet::default();
        let mut cycles = Vec::new();
        for start in &self.in_source_order {
            if cyclic.contains(start)
                && !found.contains(start)
                && let Some(cycle) = self.shortest_cycle_from(*start)
            {
                found.extend(cycle.members());
                cycles.push(cycle);
            }
        }
        cycles
    }

    fn members_of_a_cycle(&self) -> FxHashSet<BindingId> {
        let used: FxHashMap<BindingId, Vec<BindingId>> = (self.reads.iter())
            .map(|(user, reads)| (*user, reads.iter().map(|read| read.used).collect()))
            .collect();
        StronglyConnected::new(&used)
            .run(&self.in_source_order)
            .into_iter()
            .filter(|component| match component.as_slice() {
                [only] => used[only].contains(only),
                _ => true,
            })
            .flatten()
            .collect()
    }

    fn collect(&mut self, user: BindingId, value: &Expr) {
        match value.kind() {
            ExprKind::Leaf(Leaf::Var(used)) if self.reads.contains_key(used) => {
                let read = ValueUse {
                    user,
                    used: *used,
                    span: value.span(),
                };
                self.reads.entry(user).or_default().push(read);
            }
            _ => Self::parts_that_run(value)
                .into_iter()
                .for_each(|child| self.collect(user, child)),
        }
    }

    fn parts_that_run(value: &Expr) -> Vec<&Expr> {
        match value.kind() {
            ExprKind::Fn(_) | ExprKind::Infer(_) => Vec::new(),
            ExprKind::Call(callee, _) => {
                let mut parts = value.children();
                parts.extend(Self::function_literal(callee).map_or(Vec::new(), Expr::children));
                parts
            }
            _ => value.children(),
        }
    }

    fn function_literal(callee: &Expr) -> Option<&Expr> {
        match callee.kind() {
            ExprKind::Fn(_) => Some(callee),
            ExprKind::Control(Control::Block(block)) => {
                Self::held_value(block).and_then(Self::function_literal)
            }
            _ => None,
        }
    }

    fn held_value(block: &Block) -> Option<&Expr> {
        match block.items.as_slice() {
            [BodyItem::Expr(value)] => Some(value),
            [BodyItem::Let(binder, value), BodyItem::Expr(result)] => {
                matches!(result.kind(), ExprKind::Leaf(Leaf::Var(name)) if *name == binder.binding)
                    .then_some(value)
            }
            _ => None,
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
