use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::text::text_position::TextPositions;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub struct RewriteSearch {
    rewritten: FxHashSet<BindingId>,
    passing_on: FxHashMap<BindingId, Vec<BindingId>>,
}

impl RewriteSearch {
    pub fn function(&mut self, definition: &TypedDefinition) {
        self.expr(definition.binding, &definition.value);
    }

    pub fn method_body(&mut self, definition: &TypedDefinition) {
        if !definition.value.ty.is_concrete() {
            self.rewritten.insert(definition.binding);
        }
        self.function(definition);
    }

    pub fn filled(mut self) -> FxHashSet<BindingId> {
        let mut waiting: Vec<BindingId> = self.rewritten.iter().copied().collect();
        while let Some(function) = waiting.pop() {
            for callee in self.passing_on.remove(&function).unwrap_or_default() {
                if self.rewritten.insert(callee) {
                    waiting.push(callee);
                }
            }
        }
        self.rewritten
    }

    fn expr(&mut self, function: BindingId, expr: &TypedExpr) {
        let holds_text = TextPositions::holds_text(&expr.ty);
        if holds_text || Self::ends_in_an_unstated_reference(expr) {
            self.rewritten.insert(function);
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(used, _)) if holds_text => {
                self.rewritten.insert(*used);
            }
            TypedExprKind::Leaf(TypedLeaf::Global(used, _)) if !expr.ty.is_concrete() => {
                self.passing_on.entry(function).or_default().push(*used);
            }
            _ => (expr.children().into_iter()).for_each(|child| self.expr(function, child)),
        }
    }

    fn ends_in_an_unstated_reference(expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Control(control) if !expr.ty.is_reference() => {
                (control.results().first()).is_some_and(|result| result.ty.is_reference())
            }
            _ => false,
        }
    }
}
