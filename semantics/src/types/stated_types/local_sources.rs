use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use super::local_source::LocalSource;
use crate::core::BindingId;
use crate::types::typed::{TypedBinder, TypedControl, TypedExpr, TypedExprKind};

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

    pub fn source(
        &self,
        local: BindingId,
        let_states_its_type: impl Fn(&TypedBinder, &TypedExpr) -> bool,
    ) -> Option<LocalSource<'v>> {
        (self.sources)
            .get_or_init(|| self.collected(let_states_its_type))
            .get(&local)
            .copied()
    }

    fn collected(
        &self,
        let_states_its_type: impl Fn(&TypedBinder, &TypedExpr) -> bool,
    ) -> FxHashMap<BindingId, LocalSource<'v>> {
        let untyped_lets = (self.function.let_bindings())
            .filter(|(binder, value)| !let_states_its_type(binder, value))
            .map(|(binder, value)| (binder.binding, LocalSource::Value(value)));
        let mut sources: FxHashMap<BindingId, LocalSource<'v>> = untyped_lets.collect();
        Self::add_matched_names(self.function, &mut sources);
        sources
    }

    fn add_matched_names(expr: &'v TypedExpr, sources: &mut FxHashMap<BindingId, LocalSource<'v>>) {
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind {
            for arm in &matched.arms {
                let source = LocalSource::Matched(&matched.value, &arm.pattern);
                let names = arm.pattern.binders().into_iter();
                sources.extend(names.map(|name| (name.binding, source)));
            }
        }
        for child in expr.children() {
            Self::add_matched_names(child, sources);
        }
    }
}
