use rustc_hash::FxHashSet;

use super::closure_parts::ClosureParts;
use super::loan_rules::LoanRules;
use super::moving::Moving;
use crate::core::BindingId;
use crate::ownership::signatures::ResultClosures;
use crate::types::{
    PassedCall, Type, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf,
};

#[derive(Default)]
pub struct CopiedClosures {
    bindings: FxHashSet<BindingId>,
    makers: FxHashSet<BindingId>,
}

impl CopiedClosures {
    pub fn bind_parameters(&mut self, parameters: &[TypedBinder]) {
        let without_impl =
            (parameters.iter()).filter(|parameter| !matches!(parameter.ty, Type::Function(..)));
        self.bindings
            .extend(without_impl.map(|parameter| parameter.binding));
    }

    pub fn bind(&mut self, binding: BindingId, value: &TypedExpr, rules: &LoanRules<'_>) {
        if !rules.borrow_holding_types().can_keep_a_closure(&value.ty) {
            return;
        }
        if let TypedExprKind::Fn(closure) = &value.kind {
            self.bind_locals_of(&closure.body, rules);
        }
        if self.is_copied(value, rules) {
            self.bindings.insert(binding);
        }
        if self.makes_copies(value, rules) {
            self.makers.insert(binding);
        }
    }

    pub fn contain(&self, binding: BindingId) -> bool {
        self.bindings.contains(&binding)
    }

    fn bind_locals_of(&mut self, block: &TypedBlock, rules: &LoanRules<'_>) {
        let result = block
            .tail()
            .filter(|result| rules.borrow_holding_types().can_keep_a_closure(&result.ty));
        let Some(result) = result else {
            return;
        };
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                self.bind(binder.binding, value, rules);
            }
        }
        if let TypedExprKind::Control(TypedControl::Block(inner)) = &result.kind {
            self.bind_locals_of(inner, rules);
        }
    }

    fn is_copied(&self, value: &TypedExpr, rules: &LoanRules<'_>) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.bindings.contains(binding),
            TypedExprKind::Leaf(_) | TypedExprKind::Recur(_) => true,
            TypedExprKind::Fn(closure) => self.is_copied_closure(closure, rules),
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).all(|result| self.is_copied(result, rules))
            }
            _ => self.is_computed_copied(value, rules),
        }
    }

    fn is_computed_copied(&self, value: &TypedExpr, rules: &LoanRules<'_>) -> bool {
        let templates = rules.value_uses().called_templates();
        if templates.never_return_from(value) {
            return true;
        }
        match PassedCall::of(value) {
            Some(call) => self.is_result_copied(&call, rules),
            None => self.are_parts_copied(value.children().into_iter(), rules),
        }
    }

    fn is_copied_closure(&self, closure: &TypedLambda, rules: &LoanRules<'_>) -> bool {
        closure.facts.changed_capture.is_none()
            && (ClosureParts::taken_by(closure, rules).iter()).all(|part| {
                match rules.move_rules().moving(&part.captured) {
                    None => true,
                    Some(Moving::WithItsClosures) => self.contain(part.place.root()),
                    Some(Moving::Always) => false,
                }
            })
    }

    fn is_result_copied(&self, call: &PassedCall<'_>, rules: &LoanRules<'_>) -> bool {
        match rules.ties().closures_in_the_result_of(call.callee) {
            ResultClosures::Hidden(_) | ResultClosures::HiddenOnceInstantiated => false,
            ResultClosures::Pointers => true,
            ResultClosures::FromArguments => {
                let arguments = call.arguments.iter().map(|argument| &argument.value);
                self.makes_copies(call.callee, rules) || self.are_parts_copied(arguments, rules)
            }
        }
    }

    fn are_parts_copied<'e>(
        &self,
        parts: impl Iterator<Item = &'e TypedExpr>,
        rules: &LoanRules<'_>,
    ) -> bool {
        let mut holders = parts
            .filter(|part| rules.borrow_holding_types().can_keep_a_closure(&part.ty))
            .peekable();
        holders.peek().is_some() && holders.all(|part| self.is_copied(part, rules))
    }

    fn makes_copies(&self, maker: &TypedExpr, rules: &LoanRules<'_>) -> bool {
        match &maker.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.makers.contains(binding),
            TypedExprKind::Fn(closure) => {
                (closure.body.tail()).is_some_and(|result| self.is_copied(result, rules))
            }
            _ => false,
        }
    }
}
