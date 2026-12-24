use rustc_hash::FxHashSet;

use super::assigned_in_place::AssignedInPlace;
use super::bound_before::BoundBefore;
use super::bound_names::BoundNames;
use super::callee_definitions::CalleeDefinitions;
use super::lift_placement::LiftPlacement;
use super::owner_rules::OwnerRules;
use super::released_temporary::ReleasedTemporary;
use super::short_form::ShortForm;
use super::template::call_layout::TemplateCallLayout;
use super::template_call_layouts::TemplateCallLayouts;
use super::tree_position::TreePosition;
use super::written_type_call::WrittenTypeCall;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope};
use crate::types::{PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

pub struct TemporarySearch<'r, 'p, 'e> {
    program: &'p TypedProgram,
    released: ReleasedTemporary<'r, 'p>,
    short_form: ShortForm<'p>,
    template_call_layouts: TemplateCallLayouts<'p>,
    written_type_calls: WrittenTypeCall<'p>,
    path: Vec<&'e TypedExpr>,
    root: Option<usize>,
    lifted: FxHashSet<*const TypedExpr>,
    lifts: Vec<Box<dyn LiftPlacement>>,
}

impl<'r, 'p, 'e> TemporarySearch<'r, 'p, 'e> {
    const ROOT_LENGTH: usize = 1;

    pub fn new(rules: &'r OwnerRules<'p>, names: BoundNames<'r, 'p>) -> Self {
        let (program, plan) = (rules.program(), rules.plan());
        Self {
            program,
            released: ReleasedTemporary::new(rules, names),
            short_form: ShortForm::new(CalleeDefinitions::new(plan)),
            template_call_layouts: TemplateCallLayouts::new(plan),
            written_type_calls: WrittenTypeCall::new(program, plan),
            path: Vec::new(),
            root: Some(0),
            lifted: FxHashSet::default(),
            lifts: Vec::new(),
        }
    }

    pub fn bound_lifts(mut self, value: &'e TypedExpr) -> Vec<Box<dyn LiftPlacement>> {
        self.path.push(value);
        if LendingExpression::new(value).may_lend() {
            self.visit(value, TemporaryScope::Binding);
        }
        self.binding_blocks(value);
        self.lifts
    }

    pub fn statement_lifts(mut self, value: &'e TypedExpr) -> Vec<Box<dyn LiftPlacement>> {
        self.path.push(value);
        self.binding_blocks(value);
        self.lifts
    }

    fn binding_blocks(&mut self, expr: &'e TypedExpr) {
        if self.is_lifted(expr) {
            return;
        }
        if self.path.len() > Self::ROOT_LENGTH && self.ends_its_temporaries(expr) {
            self.visit_escaping(expr);
        }
        if self.emits_its_own_statements(expr) {
            return;
        }
        let layout = self.template_call_layouts.layout_of(expr);
        if layout.binds_arguments() {
            self.visit(expr, TemporaryScope::Binding);
        }
        match PassedCall::of(expr) {
            Some(PassedCall { callee, arguments }) => {
                let values = arguments.iter().map(|argument| &argument.value);
                self.child_binding_blocks(std::iter::once(callee).chain(values), &layout);
            }
            None => self.child_binding_blocks(expr.children(), &layout),
        }
    }

    fn ends_its_temporaries(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Control(_) => self.written_type_calls.with_fixed_type(expr).is_none(),
            TypedExprKind::Call(callee, _) => TypedLambda::inlinable_literal(callee).is_some(),
            _ => false,
        }
    }

    fn visit_escaping(&mut self, expr: &'e TypedExpr) {
        let within_the_value = self.released;
        self.released = within_the_value.of_an_escaping_borrow();
        self.visit(expr, TemporaryScope::Statement);
        self.released = within_the_value;
    }

    fn child_binding_blocks(
        &mut self,
        children: impl IntoIterator<Item = &'e TypedExpr>,
        layout: &TemplateCallLayout,
    ) {
        for (position, child) in children.into_iter().enumerate() {
            if !matches!(child.kind, TypedExprKind::Leaf(_)) && !layout.defers_child(position) {
                self.path.push(child);
                self.binding_blocks(child);
                self.path.pop();
            }
        }
    }

    fn emits_its_own_statements(&self, expr: &TypedExpr) -> bool {
        let has_its_own_body = matches!(
            expr.kind,
            TypedExprKind::Fn(_)
                | TypedExprKind::Control(TypedControl::Block(_) | TypedControl::Match(_))
        );
        has_its_own_body && self.written_type_calls.with_fixed_type(expr).is_none()
    }

    fn is_lifted(&self, expr: &TypedExpr) -> bool {
        self.lifted.contains(&std::ptr::from_ref(expr))
    }

    fn visit(&mut self, expr: &'e TypedExpr, scope: TemporaryScope) {
        if self.program.type_holds_borrow(&expr.ty) {
            LendingExpression::new(expr).for_each_loan(scope, |loan| self.take(loan));
        }
    }

    fn take(&mut self, loan: Loan<'e>) {
        match loan {
            Loan::Temporary(temporary) => self.lift_argument(temporary),
            Loan::Operand(operand, scope) | Loan::Place(operand, scope) => {
                self.operand(operand, scope)
            }
            Loan::Through(borrow) => self.through(borrow),
        }
    }

    fn operand(&mut self, operand: &'e TypedExpr, scope: TemporaryScope) {
        self.path.push(operand);
        let lending = LendingExpression::new(operand);
        match lending.borrowed_temporary() {
            Some(inner) if scope == TemporaryScope::Statement && lending.borrows_a_borrow() => {
                self.borrowed_borrow(inner)
            }
            Some(temporary) if scope == TemporaryScope::Statement => self.borrowed(temporary),
            _ => self.visit(operand, scope),
        }
        self.path.pop();
    }

    fn borrowed_borrow(&mut self, inner: &'e TypedExpr) {
        if self.binds_before() {
            return self.borrowed(inner);
        }
        if self.releases(inner) {
            return self.operand(inner, TemporaryScope::Statement);
        }
        let in_place = AssignedInPlace::of_written_borrow(TreePosition::along(&self.path));
        self.operand(inner, TemporaryScope::Statement);
        self.lifts.push(Box::new(in_place));
    }

    fn releases(&mut self, temporary: &'e TypedExpr) -> bool {
        self.path.push(temporary);
        let releases = self.released.is_last_of(&self.path);
        self.path.pop();
        releases
    }

    fn borrowed(&mut self, temporary: &'e TypedExpr) {
        let in_place = AssignedInPlace::of_written_borrow(TreePosition::along(&self.path));
        self.path.push(temporary);
        self.lift(in_place);
        self.path.pop();
    }

    fn through(&mut self, borrow: &'e TypedExpr) {
        self.path.push(borrow);
        self.take(LendingExpression::new(borrow).loan_through());
        self.path.pop();
    }

    fn lift_argument(&mut self, temporary: &'e TypedExpr) {
        self.path.push(temporary);
        let in_place = AssignedInPlace::of_argument(TreePosition::along(&self.path));
        self.lift(in_place);
        self.path.pop();
    }

    fn lift(&mut self, in_place: AssignedInPlace) {
        let temporary = self.path[self.path.len() - 1];
        if self.is_lifted(temporary) {
            return;
        }
        if self.released.is_last_of(&self.path) {
            return self.visit(temporary, TemporaryScope::Statement);
        }
        self.lifted.insert(std::ptr::from_ref(temporary));
        let placement = self.placement(in_place);
        let inner_scope = placement.inner_scope();
        let inner_root = (inner_scope == TemporaryScope::Binding).then_some(self.path.len() - 1);
        let outer_root = std::mem::replace(&mut self.root, inner_root);
        self.visit(temporary, inner_scope);
        self.root = outer_root;
        self.lifts.push(placement);
    }

    fn placement(&self, in_place: AssignedInPlace) -> Box<dyn LiftPlacement> {
        if self.binds_before() {
            Box::new(BoundBefore::new(TreePosition::along(&self.path)))
        } else {
            Box::new(in_place)
        }
    }

    fn binds_before(&self) -> bool {
        self.root
            .is_some_and(|root| self.short_form.admits(&self.path[root..]))
    }
}
