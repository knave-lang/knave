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

pub struct CopiedClosures<'w> {
    rules: &'w LoanRules<'w>,
    bindings: FxHashSet<BindingId>,
    makers: FxHashSet<BindingId>,
}

impl<'w> CopiedClosures<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self {
            rules,
            bindings: FxHashSet::default(),
            makers: FxHashSet::default(),
        }
    }

    pub fn bind_parameters(&mut self, parameters: &[TypedBinder]) {
        let without_impl =
            (parameters.iter()).filter(|parameter| !matches!(parameter.ty, Type::Function(..)));
        self.bindings
            .extend(without_impl.map(|parameter| parameter.binding));
    }

    pub fn bind(&mut self, binding: BindingId, value: &TypedExpr) {
        if !self
            .rules
            .borrow_holding_types()
            .can_keep_a_closure(&value.ty)
        {
            return;
        }
        if let TypedExprKind::Fn(closure) = &value.kind {
            self.bind_locals_of(&closure.body);
        }
        if self.is_copied(value) {
            self.bindings.insert(binding);
        }
        if self.makes_copies(value) {
            self.makers.insert(binding);
        }
    }

    pub fn contain(&self, binding: BindingId) -> bool {
        self.bindings.contains(&binding)
    }

    fn bind_locals_of(&mut self, block: &TypedBlock) {
        let result = block.tail().filter(|result| {
            self.rules
                .borrow_holding_types()
                .can_keep_a_closure(&result.ty)
        });
        let Some(result) = result else {
            return;
        };
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                self.bind(binder.binding, value);
            }
        }
        if let TypedExprKind::Control(TypedControl::Block(inner)) = &result.kind {
            self.bind_locals_of(inner);
        }
    }

    fn is_copied(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.bindings.contains(binding),
            TypedExprKind::Leaf(_) | TypedExprKind::Recur(_) => true,
            TypedExprKind::Fn(closure) => self.is_copied_closure(closure),
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).all(|result| self.is_copied(result))
            }
            _ => self.is_computed_copied(value),
        }
    }

    fn is_computed_copied(&self, value: &TypedExpr) -> bool {
        let templates = self.rules.value_uses().called_templates();
        if templates.never_return_from(value) {
            return true;
        }
        match PassedCall::of(value) {
            Some(call) => self.is_result_copied(&call),
            None => self.are_parts_copied(value.children().into_iter()),
        }
    }

    fn is_copied_closure(&self, closure: &TypedLambda) -> bool {
        closure.facts.changed_capture.is_none()
            && (ClosureParts::taken_by(closure, self.rules).iter()).all(|part| {
                match self.rules.type_moves().moving(part.captured()) {
                    None => true,
                    Some(Moving::WithItsClosures) => self.contain(part.place().root()),
                    Some(Moving::Always) => false,
                }
            })
    }

    fn is_result_copied(&self, call: &PassedCall<'_>) -> bool {
        match self.rules.ties().closures_in_the_result_of(call.callee) {
            ResultClosures::Hidden(_) | ResultClosures::HiddenOnceInstantiated => false,
            ResultClosures::Pointers => true,
            ResultClosures::FromArguments => {
                let arguments = call.arguments.iter().map(|argument| &argument.value);
                self.makes_copies(call.callee) || self.are_parts_copied(arguments)
            }
        }
    }

    fn are_parts_copied<'e>(&self, parts: impl Iterator<Item = &'e TypedExpr>) -> bool {
        let mut holders = parts
            .filter(|part| {
                self.rules
                    .borrow_holding_types()
                    .can_keep_a_closure(&part.ty)
            })
            .peekable();
        holders.peek().is_some() && holders.all(|part| self.is_copied(part))
    }

    fn makes_copies(&self, maker: &TypedExpr) -> bool {
        match &maker.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.makers.contains(binding),
            TypedExprKind::Fn(closure) => {
                (closure.body.tail()).is_some_and(|result| self.is_copied(result))
            }
            _ => false,
        }
    }
}
