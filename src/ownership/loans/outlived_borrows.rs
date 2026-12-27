use super::holdings::Holdings;
use super::loan_rules::LoanRules;
use crate::core::ArgumentArrangement;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};
use crate::types::{Type, TypedExpr, TypedExprKind};

pub struct OutlivedBorrows<'r> {
    rules: &'r LoanRules<'r>,
}

impl<'r> OutlivedBorrows<'r> {
    pub fn new(rules: &'r LoanRules<'r>) -> Self {
        Self { rules }
    }

    pub fn kept_in(&self, expr: &TypedExpr, held: Holdings) -> Holdings {
        match self.type_given_by_a_call(expr) {
            Some(given) => self.kept_as(given, held),
            None => held,
        }
    }

    fn type_given_by_a_call<'e>(&self, expr: &'e TypedExpr) -> Option<&'e Type> {
        match &expr.kind {
            TypedExprKind::Call(callee, _) => self.type_given_by(callee),
            TypedExprKind::Try { .. } => Some(&expr.ty),
            TypedExprKind::Leaf(_)
            | TypedExprKind::Fn(_)
            | TypedExprKind::Recur(_)
            | TypedExprKind::Infer(_)
            | TypedExprKind::Borrow(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Control(_)
            | TypedExprKind::Struct(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Assign(_)
            | TypedExprKind::TraitObject(..) => None,
        }
    }

    fn type_given_by<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type> {
        if matches!(callee.kind, TypedExprKind::Fn(_)) {
            return None;
        }
        (callee.ty.function_result())
            .filter(|result| self.nests_a_borrow(result) && !self.only_arranges_arguments(callee))
    }

    pub fn kept_as(&self, ty: &Type, held: Holdings) -> Holdings {
        if held.is_empty() {
            return held;
        }
        held.moved(&self.links_in(ty))
    }

    pub fn links_in(&self, ty: &Type) -> SlotLinks {
        if self.nests_a_borrow(ty) {
            self.rules.values().outlived_by_references(ty)
        } else {
            SlotMove::STAY.into()
        }
    }

    fn nests_a_borrow(&self, ty: &Type) -> bool {
        match ty {
            Type::Ref(_, referent) | Type::Mut(_, referent) => {
                self.rules.borrow_holding_types().include(referent)
            }
            Type::Named(_, arguments) => {
                (arguments.iter()).any(|argument| self.nests_a_borrow(argument))
            }
            _ => false,
        }
    }

    fn only_arranges_arguments(&self, callee: &TypedExpr) -> bool {
        let templates = &self
            .rules
            .values()
            .fields()
            .parts()
            .program()
            .templates
            .borrows;
        templates.read_template(callee, false, |template, _| {
            ArgumentArrangement::of(template).is_the_whole_template()
        })
    }
}
