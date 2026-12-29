use super::borrow_end::BorrowEnd;
use super::bound_names::BoundNames;
use super::copied_parts::CopiedParts;
use super::form_statements::FormStatements;
use super::found_temporaries::FoundTemporaries;
use super::released_temporary::ReleasedTemporary;
use super::statement_start::StatementStart;
use crate::emit::assigned_in_place::AssignedInPlace;
use crate::emit::callee_definitions::CalleeDefinitions;
use crate::emit::owner_rules::OwnerRules;
use crate::emit::short_form::ShortForm;
use crate::emit::template::call_layout::TemplateCallLayout;
use crate::emit::template_call_layouts::TemplateCallLayouts;
use crate::emit::tree_position::TreePosition;
use crate::types::owners::{BlockLoans, CalledBody, LendingExpression, Loan, TemporaryScope};
use crate::types::{PassedCall, TypedExpr, TypedExprKind};

mod last_forms;

use last_forms::LastForms;

pub struct TemporarySearch<'r, 'p, 'e> {
    released: ReleasedTemporary<'r, 'p>,
    copied_parts: CopiedParts<'r, 'p>,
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
            released: ReleasedTemporary::new(rules, names),
            copied_parts: CopiedParts::new(rules),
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
        self.blocks_within(value);
        self.found
    }

    pub fn of_statement(mut self, value: &'e TypedExpr) -> FoundTemporaries {
        self.path.push(value);
        self.blocks_within(value);
        self.found
    }

    fn blocks_within(&mut self, expr: &'e TypedExpr) {
        if self.statements.have_nothing_to_own(expr) {
            return;
        }
        if self.path.len() > Self::ROOT_LENGTH && self.statements.end_temporaries(expr) {
            self.escaping(|search| search.visit(expr, TemporaryScope::Statement));
        }
        if self.statements.hold_their_own_owners(expr) {
            let scrutinee = self.statements.scrutinee_of_unsure_arms(expr);
            let is_searched = !self.released.keeps_each_temporary();
            return self.blocks_of_each(scrutinee.filter(|_| is_searched));
        }
        let layout = self.template_call_layouts.layout_of(expr);
        if layout.binds_arguments() {
            self.visit(expr, TemporaryScope::Binding);
        } else {
            let loans = self.statements.loans(expr, &layout);
            self.escaping(|search| loans.into_iter().for_each(|loan| search.take(loan)));
        }
        match PassedCall::of(expr) {
            Some(PassedCall { callee, arguments }) => {
                let values = arguments.iter().map(|argument| &argument.value);
                self.blocks_of_the_children(std::iter::once(callee).chain(values), &layout);
            }
            None => self.blocks_of_the_children(expr.children(), &layout),
        }
    }

    fn escaping(&mut self, visit: impl FnOnce(&mut Self)) {
        let within_the_value = self.released;
        self.released = within_the_value.of_an_escaping_borrow();
        visit(self);
        self.released = within_the_value;
    }

    fn blocks_of_the_children(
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
                self.blocks_within(child);
            }
            self.path.pop();
        }
    }

    fn deferred_blocks(&mut self, child: &'e TypedExpr) {
        let outer = self.deferred_from;
        self.deferred_from = outer.or(Some(self.path.len() - 1));
        self.blocks_within(child);
        self.deferred_from = outer;
    }

    fn visit(&mut self, expr: &'e TypedExpr, scope: TemporaryScope) {
        if self.statements.may_lend(expr) || self.released.may_lend_a_part(&self.path) {
            LendingExpression::new(expr).for_each_loan(scope, |loan| self.take(loan));
        }
        if let (TypedExprKind::Control(control), TemporaryScope::Binding) = (&expr.kind, scope) {
            self.blocks_of_each(LastForms::of_control(control));
        }
    }

    fn blocks_of_each(&mut self, forms: impl IntoIterator<Item = &'e TypedExpr>) {
        for form in forms {
            self.path.push(form);
            self.blocks_within(form);
            self.path.pop();
        }
    }

    fn take(&mut self, loan: Loan<'e>) {
        match loan {
            Loan::Temporary(temporary) => self.lift_argument(temporary),
            Loan::Operand(operand, scope) | Loan::Place(operand, scope) => {
                self.operand(operand, scope)
            }
            Loan::Through(borrow) => {
                self.path.push(borrow);
                self.take(LendingExpression::new(borrow).loan_through());
                self.path.pop();
            }
            Loan::Called(_) if self.released.keeps_each_temporary() => {}
            Loan::Called(called) => self.called_body(called),
        }
    }

    fn operand(&mut self, operand: &'e TypedExpr, scope: TemporaryScope) {
        self.path.push(operand);
        self.lift_from(operand, scope);
        self.path.pop();
    }

    fn lift_from(&mut self, operand: &'e TypedExpr, scope: TemporaryScope) {
        let lending = LendingExpression::new(operand);
        match lending.borrowed_temporary() {
            Some(inner) if scope == TemporaryScope::Statement && lending.borrows_a_borrow() => {
                self.borrowed_borrow(inner)
            }
            Some(temporary) if scope == TemporaryScope::Statement => self.borrowed(temporary),
            _ => self.visit(operand, scope),
        }
    }

    fn called_body(&mut self, called: CalledBody<'e>) {
        self.path.push(called.closure);
        BlockLoans::of_called(called).for_each(|loan| self.take(loan));
        if called.scope == TemporaryScope::Binding {
            self.blocks_of_each(LastForms::of_block(called.block));
        }
        self.path.pop();
    }

    fn borrowed_borrow(&mut self, inner: &'e TypedExpr) {
        if self.found.holds(inner) && !self.released.keeps_each_temporary() {
            return;
        }
        if self.start.admits(&self.path) {
            return self.borrowed(inner);
        }
        self.path.push(inner);
        let end = self.reachable_end();
        self.path.pop();
        match end {
            Some(BorrowEnd::InPlace) => self.operand(inner, TemporaryScope::Statement),
            Some(BorrowEnd::WithinForm(form)) => self.enclose(form),
            Some(BorrowEnd::BeyondTheValue) => {
                self.found.hold(inner);
                let in_place = AssignedInPlace::of_written_borrow(TreePosition::along(&self.path));
                self.operand(inner, TemporaryScope::Statement);
                self.found.lifts.push(Box::new(in_place));
            }
            None => {}
        }
    }

    fn reachable_end(&mut self) -> Option<BorrowEnd> {
        self.found.meets_a_temporary = true;
        let end = self.released.borrow_end(&self.path);
        let is_out_of_reach =
            self.deferred_from.is_some() && matches!(end, BorrowEnd::BeyondTheValue);
        (!is_out_of_reach).then_some(end)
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
            Some(BorrowEnd::InPlace) => self.lift_from(temporary, TemporaryScope::Statement),
            Some(BorrowEnd::WithinForm(form)) => self.enclose(form),
            Some(BorrowEnd::BeyondTheValue) => self.lift_out(temporary, in_place),
            None => {}
        }
    }

    fn lift_out(&mut self, temporary: &'e TypedExpr, in_place: AssignedInPlace) {
        self.found.hold(temporary);
        let written = self.start.placement(&self.path, in_place);
        let placement = if self.released.keeps_each_temporary() {
            written
        } else {
            self.copied_parts.placement(&self.path, written)
        };
        let outer_start = self.start;
        let outer_value = self.released;
        self.released = outer_value.of_a_value_owned_from(self.path.len() - 1);
        self.start = outer_start.of_the_last_node(&self.path, placement.inner_scope());
        self.visit(temporary, placement.value_scope());
        self.blocks_within(temporary);
        self.start = outer_start;
        self.released = outer_value;
        self.found.lifts.push(placement);
    }
}
