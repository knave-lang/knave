use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{Block, Expr, ExprKind};
use crate::expand::MacroCallLookup;
use crate::source::Span;

pub struct SinglePassCalls<'p> {
    calls: &'p dyn MacroCallLookup,
    found: FxHashMap<Span, Rc<str>>,
}

impl<'p> SinglePassCalls<'p> {
    pub fn new(calls: &'p dyn MacroCallLookup) -> Self {
        Self {
            calls,
            found: FxHashMap::default(),
        }
    }

    pub fn visit(&mut self, expr: &Expr) {
        if Self::runs_its_body_once(expr)
            && let Some(prelude_macro) = self.prelude_macro(expr.span())
        {
            self.found.insert(expr.span(), prelude_macro);
        }
    }

    pub fn into_macro_names(self) -> impl Iterator<Item = (Span, Rc<str>)> {
        self.found.into_iter()
    }

    fn runs_its_body_once(expr: &Expr) -> bool {
        let ExprKind::Call(callee, _) = expr.kind() else {
            return false;
        };
        matches!(callee.kind(), ExprKind::Fn(lambda) if !Self::repeats(&lambda.body))
    }

    fn repeats(body: &Block) -> bool {
        let mut pending: Vec<&Expr> = body.expressions().collect();
        while let Some(expr) = pending.pop() {
            match expr.kind() {
                ExprKind::Recur(_) => return true,
                ExprKind::Fn(_) => {}
                _ => pending.extend(expr.children()),
            }
        }
        false
    }

    fn prelude_macro(&self, place: Span) -> Option<Rc<str>> {
        let origin = self.calls.introducing_macro(place)?;
        origin.only_through_prelude.then_some(origin.name)
    }
}
