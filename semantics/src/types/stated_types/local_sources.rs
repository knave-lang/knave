use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use super::local_source::LocalSource;
use super::untyped_sources::{LetRule, UntypedSources};
use crate::core::BindingId;
use crate::types::typed::{
    TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
};

pub struct LocalSources<'v> {
    function: &'v TypedExpr,
    sources: OnceCell<FxHashMap<BindingId, LocalSource<'v>>>,
}

impl<'v> LocalSources<'v> {
    pub fn in_function(function: &'v TypedExpr) -> Self {
        Self {
            function,
            sources: OnceCell::new(),
        }
    }

    pub fn function(&self) -> &'v TypedExpr {
        self.function
    }

    fn collected(
        &self,
        let_states_its_type: &LetRule<'_>,
    ) -> FxHashMap<BindingId, LocalSource<'v>> {
        let mut search = SourceSearch {
            let_states_its_type,
            sources: FxHashMap::default(),
        };
        search.expr(self.function);
        search.sources
    }
}

impl UntypedSources for LocalSources<'_> {
    fn source(
        &self,
        local: BindingId,
        let_states_its_type: &LetRule<'_>,
    ) -> Option<LocalSource<'_>> {
        (self.sources)
            .get_or_init(|| self.collected(let_states_its_type))
            .get(&local)
            .copied()
    }
}

struct SourceSearch<'v, 'r> {
    let_states_its_type: &'r LetRule<'r>,
    sources: FxHashMap<BindingId, LocalSource<'v>>,
}

impl<'v> SourceSearch<'v, '_> {
    fn expr(&mut self, expr: &'v TypedExpr) {
        match &expr.kind {
            TypedExprKind::Leaf(_) => {}
            TypedExprKind::Fn(lambda) => self.block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            _ => (expr.children().into_iter()).for_each(|child| self.expr(child)),
        }
    }

    fn block(&mut self, block: &'v TypedBlock) {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item
                && !(self.let_states_its_type)(binder, value)
            {
                (self.sources).insert(binder.binding, LocalSource::Value(value));
            }
            self.expr(item.expr());
        }
    }

    fn matched(&mut self, matched: &'v TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            let source = LocalSource::Matched(&matched.value, &arm.pattern);
            let names = arm.pattern.binders().into_iter();
            (self.sources).extend(names.map(|name| (name.binding, source)));
            self.block(&arm.body);
        }
    }
}
