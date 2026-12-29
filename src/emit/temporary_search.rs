use rustc_hash::FxHashSet;

use super::assigned_in_place::AssignedInPlace;
use super::bound_before::BoundBefore;
use super::callee_definitions::CalleeDefinitions;
use super::lent_owners::LentOwners;
use super::lift_placement::LiftPlacement;
use super::plan::EmitPlan;
use super::short_form::ShortForm;
use super::template::call_layout::TemplateCallLayout;
use super::template_call_layouts::TemplateCallLayouts;
use super::tree_position::TreePosition;
use super::written_type_call::WrittenTypeCall;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope};
use crate::types::{PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedProgram};

pub struct TemporarySearch<'p, 'e> {
    program: &'p TypedProgram,
    short_form: ShortForm<'p>,
    template_call_layouts: TemplateCallLayouts<'p>,
    written_type_calls: WrittenTypeCall<'p>,
    path: Vec<&'e TypedExpr>,
    root: Option<usize>,
    owners: LentOwners<'p>,
    lifted: FxHashSet<*const TypedExpr>,
    lifts: Vec<Box<dyn LiftPlacement>>,
}

impl<'p, 'e> TemporarySearch<'p, 'e> {
    pub fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self {
            program,
            short_form: ShortForm::new(CalleeDefinitions::new(plan)),
            template_call_layouts: TemplateCallLayouts::new(plan),
            written_type_calls: WrittenTypeCall::new(program, plan),
            path: Vec::new(),
            root: Some(0),
            owners: LentOwners::Every,
            lifted: FxHashSet::default(),
            lifts: Vec::new(),
        }
    }

    pub fn of_plain_temporaries(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self {
            owners: LentOwners::plain(program, plan),
            ..Self::new(program, plan)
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
        if self.is_lifted(expr) || self.emits_its_own_statements(expr) {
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

    fn child_binding_blocks(
        &mut self,
        children: impl IntoIterator<Item = &'e TypedExpr>,
        layout: &TemplateCallLayout,
    ) {
        for (position, child) in children.into_iter().enumerate() {
            if !layout.defers_child(position) {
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
        if !self.owners.admit(&[inner]) {
            return self.operand(inner, TemporaryScope::Statement);
        }
        if self.binds_before() {
            return self.borrowed(inner);
        }
        let in_place = AssignedInPlace::of_written_borrow(TreePosition::along(&self.path));
        self.operand(inner, TemporaryScope::Statement);
        self.lifts.push(Box::new(in_place));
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
        if !self.owners.admit(&self.path) {
            return self.visit(temporary, TemporaryScope::Statement);
        }
        if !self.lifted.insert(std::ptr::from_ref(temporary)) {
            return;
        }
        let placement = self.placement(in_place);
        let inner_scope = placement.inner_scope();
        let inner_root = (inner_scope == TemporaryScope::Binding).then_some(self.path.len() - 1);
        let outer_root = std::mem::replace(&mut self.root, inner_root);
        self.visit(temporary, inner_scope);
        self.root = outer_root;
        self.lifts.push(placement);
    }

    fn placement(&self, in_place: AssignedInPlace) -> Box<dyn LiftPlacement> {
        if (self.owners).end_drops_early(self.path[self.path.len() - 1]) {
            Box::new(in_place.keeping_statement_drops())
        } else if self.binds_before() {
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
