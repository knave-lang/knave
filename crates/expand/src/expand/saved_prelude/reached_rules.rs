use std::collections::BTreeMap;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::super::ExpansionTables;
use super::rule_entries::RuleEntries;
use super::rule_global::RuleGlobal;
use super::undefined_read::UndefinedRead;
use crate::core::{BindingArena, BindingId, BindingKind, CoreModule, Expr, ExprKind, Leaf};
use crate::source::Span;

pub(super) struct ReachedRules<'t> {
    bindings: &'t BindingArena,
    definitions: FxHashMap<BindingId, &'t Rc<Expr>>,
    reached: BTreeMap<BindingId, RuleGlobal>,
}

struct GlobalRead {
    binding: BindingId,
    span: Span,
}

impl<'t> ReachedRules<'t> {
    pub(super) fn from_entries(
        entries: RuleEntries,
        tables: &'t ExpansionTables,
    ) -> Result<BTreeMap<BindingId, RuleGlobal>, UndefinedRead> {
        let mut rules = Self::with_builtins(tables);
        rules.reach_from(rules.entry_reads(entries))?;
        Ok(rules.reached)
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

    fn entry_reads(&self, entries: RuleEntries) -> Vec<GlobalRead> {
        let read = |binding| GlobalRead {
            binding,
            span: self
                .bindings
                .get(binding)
                .span()
                .expect("the lint module writes the name of each entry"),
        };
        entries.bindings().map(read).collect()
    }

    fn reach_from(&mut self, mut pending: Vec<GlobalRead>) -> Result<(), UndefinedRead> {
        while let Some(read) = pending.pop() {
            if !self.reached.contains_key(&read.binding) {
                pending.extend(self.reach(&read)?);
            }
        }
        Ok(())
    }

    fn reach(&mut self, read: &GlobalRead) -> Result<Vec<GlobalRead>, UndefinedRead> {
        let definition = *self
            .definitions
            .get(&read.binding)
            .ok_or_else(|| self.undefined(read))?;
        let global = RuleGlobal::Definition(Rc::clone(definition));
        self.reached.insert(read.binding, global);
        Ok(self.reads_in(definition))
    }

    fn undefined(&self, read: &GlobalRead) -> UndefinedRead {
        UndefinedRead {
            name: self.bindings.get(read.binding).name().to_string(),
            span: read.span,
        }
    }

    fn reads_in(&self, value: &Expr) -> Vec<GlobalRead> {
        match value.kind() {
            ExprKind::Leaf(Leaf::Var(binding)) if !self.is_local(*binding) => vec![GlobalRead {
                binding: *binding,
                span: value.span(),
            }],
            _ => value
                .children()
                .into_iter()
                .flat_map(|child| self.reads_in(child))
                .collect(),
        }
    }

    fn is_local(&self, binding: BindingId) -> bool {
        matches!(self.bindings.get(binding).kind(), BindingKind::Local)
    }
}
