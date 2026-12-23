use std::collections::BTreeMap;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::super::ExpansionTables;
use super::rule_entries::RuleEntries;
use super::rule_global::RuleGlobal;
use crate::core::{BindingArena, BindingId, BindingKind, CoreModule, Expr, References};

pub(super) struct ReachedRules<'t> {
    bindings: &'t BindingArena,
    definitions: FxHashMap<BindingId, &'t Rc<Expr>>,
    reached: BTreeMap<BindingId, RuleGlobal>,
}

impl<'t> ReachedRules<'t> {
    pub(super) fn from_entries(
        entries: RuleEntries,
        tables: &'t ExpansionTables,
    ) -> BTreeMap<BindingId, RuleGlobal> {
        let mut rules = Self::with_builtins(tables);
        rules.reach_from(entries.bindings().to_vec());
        rules.reached
    }

    fn with_builtins(tables: &'t ExpansionTables) -> Self {
        let bindings = &tables.bindings;
        let modules = tables.expanded.values();
        Self {
            bindings,
            definitions: modules.flat_map(CoreModule::definitions).collect(),
            reached: Self::builtins(bindings).collect(),
        }
    }

    fn builtins(bindings: &BindingArena) -> impl Iterator<Item = (BindingId, RuleGlobal)> + '_ {
        bindings
            .ids()
            .filter_map(|binding| match bindings.get(binding).kind() {
                BindingKind::CodeBuiltin(builtin) => Some((binding, RuleGlobal::Builtin(builtin))),
                _ => None,
            })
    }

    fn reach_from(&mut self, mut pending: Vec<BindingId>) {
        while let Some(binding) = pending.pop() {
            pending.extend(self.newly_read_by(binding));
        }
    }

    fn newly_read_by(&mut self, binding: BindingId) -> Vec<BindingId> {
        if self.reached.contains_key(&binding) {
            return Vec::new();
        }
        let value = self
            .definitions
            .get(&binding)
            .expect("each global that a lint rule reads has a definition");
        self.reached
            .insert(binding, RuleGlobal::Definition(Rc::clone(value)));
        References::of(value, self.bindings).into_globals()
    }
}
