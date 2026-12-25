use super::assigned_in_place::AssignedInPlace;
use super::borrow_end::BorrowEnd;
use super::bound_names::BoundNames;
use super::callee_definitions::CalleeDefinitions;
use super::form_statements::FormStatements;
use super::found_temporaries::FoundTemporaries;
use super::owner_rules::OwnerRules;
use super::released_temporary::ReleasedTemporary;
use super::short_form::ShortForm;
use super::statement_start::StatementStart;
use super::sure_arm::SureArm;
use super::template::call_layout::TemplateCallLayout;
use super::template_call_layouts::TemplateCallLayouts;
use super::tree_position::TreePosition;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope};
use crate::types::{PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedProgram};

pub struct TemporarySearch<'r, 'p, 'e> {
    program: &'p TypedProgram,
    released: ReleasedTemporary<'r, 'p>,
    template_call_layouts: TemplateCallLayouts<'p>,
    statements: FormStatements<'r, 'p>,
    path: Vec<&'e TypedExpr>,
    start: StatementStart<'p>,
    deferred_from: Option<usize>,
    found: FoundTemporaries,
}

impl<'r, 'p, 'e> TemporarySearch<'r, 'p, 'e> {
    const ROOT_LENGTH: usize = 1;

    pub fn new(rules: &'r OwnerRules<'p>, names: BoundNames<'r, 'p>) -> Self {
        let plan = rules.plan();
        Self {
            program: rules.program(),
            released: ReleasedTemporary::new(rules, names),
            template_call_layouts: TemplateCallLayouts::new(plan),
            statements: FormStatements::new(rules),
            path: Vec::new(),
            start: StatementStart::new(ShortForm::new(CalleeDefinitions::new(plan))),
            deferred_from: None,
            found: FoundTemporaries::default(),
        }
    }

    pub fn of_bound_value(mut self, value: &'e TypedExpr) -> FoundTemporaries {
        self.path.push(value);
        if LendingExpression::new(value).may_lend() {
            self.visit(value, TemporaryScope::Binding);
        }
        self.binding_blocks(value);
        self.found
    }

    pub fn of_statement(mut self, value: &'e TypedExpr) -> FoundTemporaries {
        self.path.push(value);
        self.binding_blocks(value);
        self.found
    }

    fn binding_blocks(&mut self, expr: &'e TypedExpr) {
        if !self.statements.have_nothing_to_own(expr) {
            self.blocks_within(expr);
        }
    }

    fn blocks_within(&mut self, expr: &'e TypedExpr) {
        if self.path.len() > Self::ROOT_LENGTH && self.statements.end_temporaries(expr) {
            self.escaping(|search| search.visit(expr, TemporaryScope::Statement));
        }
        if self.statements.hold_their_own_owners(expr) {
            return self.scrutinee_blocks(expr);
        }
        let layout = self.template_call_layouts.layout_of(expr);
        if layout.binds_arguments() {
            self.visit(expr, TemporaryScope::Binding);
        } else {
            let loans = self.statements.loans(expr, &layout);
            if !loans.is_empty() {
                self.escaping(|search| loans.into_iter().for_each(|loan| search.take(loan)));
            }
        }
        match PassedCall::of(expr) {
            Some(PassedCall { callee, arguments }) => {
                let values = arguments.iter().map(|argument| &argument.value);
                self.child_binding_blocks(std::iter::once(callee).chain(values), &layout);
            }
            None => self.child_binding_blocks(expr.children(), &layout),
        }
    }

    fn scrutinee_blocks(&mut self, expr: &'e TypedExpr) {
        let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind else {
            return;
        };
        if SureArm::sole_of(matched, self.program).is_none() {
            self.path.push(&matched.value);
            self.binding_blocks(&matched.value);
            self.path.pop();
        }
    }

    fn escaping(&mut self, visit: impl FnOnce(&mut Self)) {
        let within_the_value = self.released;
        self.released = within_the_value.of_an_escaping_borrow();
        visit(self);
        self.released = within_the_value;
    }

    fn child_binding_blocks(
        &mut self,
        children: impl IntoIterator<Item = &'e TypedExpr>,
        layout: &TemplateCallLayout,
    ) {
        for (position, child) in children.into_iter().enumerate() {
            if matches!(child.kind, TypedExprKind::Leaf(_)) {
                continue;
            }
            self.path.push(child);
            if layout.defers_child(position) {
                self.deferred_blocks(child);
            } else {
                self.binding_blocks(child);
            }
            self.path.pop();
        }
    }

    fn deferred_blocks(&mut self, child: &'e TypedExpr) {
        let outer = self.deferred_from;
        self.deferred_from = outer.or(Some(self.path.len() - 1));
        self.binding_blocks(child);
        self.deferred_from = outer;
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
        if self.start.admits(&self.path) {
            return self.borrowed(inner);
        }
        self.path.push(inner);
        let end = self.reachable_end();
        self.path.pop();
        match end {
            Some(BorrowEnd::InPlace) => self.operand(inner, TemporaryScope::Statement),
            Some(BorrowEnd::WithinForm(form)) => self.enclose(form),
            Some(BorrowEnd::BeyondTheValue) => self.assign_borrowed_borrow(inner),
            None => {}
        }
    }

    fn reachable_end(&self) -> Option<BorrowEnd> {
        let end = self.released.borrow_end(&self.path);
        let is_out_of_reach =
            self.deferred_from.is_some() && matches!(end, BorrowEnd::BeyondTheValue);
        (!is_out_of_reach).then_some(end)
    }

    fn assign_borrowed_borrow(&mut self, inner: &'e TypedExpr) {
        let in_place = AssignedInPlace::of_written_borrow(TreePosition::along(&self.path));
        self.operand(inner, TemporaryScope::Statement);
        self.found.lifts.push(Box::new(in_place));
    }

    fn enclose(&mut self, form: usize) {
        if self.deferred_from.is_none_or(|deferred| form >= deferred) {
            let form = TreePosition::along(&self.path[..=form]);
            self.found.enclosed.add(form);
        }
    }

    fn borrowed(&mut self, temporary: &'e TypedExpr) {
        let in_place = AssignedInPlace::of_written_borrow(TreePosition::along(&self.path));
        self.path.push(temporary);
        self.lift(temporary, in_place);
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
        self.lift(temporary, in_place);
        self.path.pop();
    }

    fn lift(&mut self, temporary: &'e TypedExpr, in_place: AssignedInPlace) {
        if self.found.holds(temporary) {
            return;
        }
        match self.reachable_end() {
            Some(BorrowEnd::InPlace) => self.visit(temporary, TemporaryScope::Statement),
            Some(BorrowEnd::WithinForm(form)) => self.enclose(form),
            Some(BorrowEnd::BeyondTheValue) => self.lift_out(temporary, in_place),
            None => {}
        }
    }

    fn lift_out(&mut self, temporary: &'e TypedExpr, in_place: AssignedInPlace) {
        self.found.hold(temporary);
        let placement = self.start.placement(&self.path, in_place);
        let inner_scope = placement.inner_scope();
        let outer_start = self.start;
        self.start = outer_start.of_the_last_node(&self.path, inner_scope);
        self.visit(temporary, inner_scope);
        self.blocks_within(temporary);
        self.start = outer_start;
        self.found.lifts.push(placement);
    }
}
