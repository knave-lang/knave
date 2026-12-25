use rustc_hash::FxHashSet;

use super::{LendingExpression, LentLocals, Loan, TemporaryScope};
use crate::core::TemplatePlaceholders;
use crate::source::Span;
use crate::types::{
    PassedCall, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedProgram,
};

pub struct OwnerLifting<'p> {
    program: &'p TypedProgram,
}

impl<'p> OwnerLifting<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn for_statement<'e>(&self, statement: &'e TypedExpr) -> LiftedOwners<'p, 'e> {
        let mut owners = LiftedOwners::none(self.program);
        owners.bound_by_templates(statement);
        owners
    }

    pub fn for_binding<'e>(&self, bound: &'e TypedExpr) -> LiftedOwners<'p, 'e> {
        let mut owners = self.for_statement(bound);
        owners.bound_value(bound);
        owners
    }
}

pub struct LiftedOwners<'p, 'e> {
    program: &'p TypedProgram,
    values: FxHashSet<Span>,
    locals: Vec<&'e TypedBinder>,
}

impl<'p, 'e> LiftedOwners<'p, 'e> {
    fn none(program: &'p TypedProgram) -> Self {
        Self {
            program,
            values: FxHashSet::default(),
            locals: Vec::new(),
        }
    }

    pub fn keep_value(&self, value: Span) -> bool {
        self.values.contains(&value)
    }

    pub fn locals(&self) -> &[&'e TypedBinder] {
        &self.locals
    }

    fn bound_value(&mut self, bound: &'e TypedExpr) {
        self.visit(bound, TemporaryScope::Binding);
        if let TypedExprKind::Control(TypedControl::Block(block)) = &bound.kind
            && self.program.type_holds_borrow(&bound.ty)
        {
            self.kept_block(block);
        }
    }

    fn kept_block(&mut self, block: &'e TypedBlock) {
        let lent = LentLocals::of(self.program, block);
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                self.bound_by_templates(value);
                self.bound_value(value);
                if lent.contains(&binder.binding) {
                    self.locals.push(binder);
                }
            }
        }
    }

    fn bound_by_templates(&mut self, expr: &'e TypedExpr) {
        let has_its_own_statements = matches!(
            expr.kind,
            TypedExprKind::Fn(_)
                | TypedExprKind::Control(TypedControl::Block(_) | TypedControl::Match(_))
                | TypedExprKind::Recur(_)
        );
        if has_its_own_statements {
            return;
        }
        if self.binds_its_arguments(expr) {
            self.visit(expr, TemporaryScope::Binding);
        }
        for child in expr.children() {
            self.bound_by_templates(child);
        }
    }

    fn binds_its_arguments(&self, expr: &TypedExpr) -> bool {
        PassedCall::of(expr).is_some_and(|call| {
            (self.program.template_borrows).read_template(call.callee, false, |parsed, _| {
                TemplatePlaceholders::of(parsed).are_repeated_or_reordered()
            })
        })
    }

    fn visit(&mut self, expr: &'e TypedExpr, scope: TemporaryScope) {
        if self.program.type_holds_borrow(&expr.ty) {
            LendingExpression::new(expr).for_each_loan(scope, |loan| self.take(loan));
        }
    }

    fn take(&mut self, loan: Loan<'e>) {
        match loan {
            Loan::Temporary(temporary) => self.lift(temporary),
            Loan::Operand(operand, scope) | Loan::Place(operand, scope) => {
                self.operand(operand, scope);
            }
            Loan::Through(borrow) => self.take(LendingExpression::new(borrow).loan_through()),
        }
    }

    fn operand(&mut self, operand: &'e TypedExpr, scope: TemporaryScope) {
        let lifted_before = self.values.len();
        match LendingExpression::new(operand).borrowed_temporary() {
            Some(temporary) if scope == TemporaryScope::Statement => self.lift(temporary),
            _ => self.visit(operand, scope),
        }
        if self.values.len() > lifted_before {
            self.values.insert(operand.span);
        }
    }

    fn lift(&mut self, temporary: &'e TypedExpr) {
        self.values.insert(temporary.span);
        self.visit(temporary, TemporaryScope::Statement);
    }
}

#[cfg(test)]
mod tests {
    use super::{LiftedOwners, OwnerLifting};
    use crate::types::{TypedExpr, TypedProgramFixture};

    struct LiftingFixture {
        program: TypedProgramFixture,
    }

    impl LiftingFixture {
        const SOURCE: &str = "
            (defstruct page :title string)
            (type make-page (fn ((ref str)) page))
            (defn make-page (name) (->page :title (str name)))
            (type title-of (fn ((ref page)) (ref string)))
            (defn title-of (p) (ref (:title p)))
            (defn through-a-borrow (name)
              (local t (some (:title (ref (ref (make-page name)))))) t)
            (defn passed-on (name)
              (local t (some (title-of (ref (make-page name))))) t)
            (defn without-a-temporary (name)
              (local t (some (title-of name))) t)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn kept_by_the_binding_of(&self, function: &str) -> Vec<&'static str> {
            let bound = self.program.last_let_value(function);
            let owners = OwnerLifting::new(self.program.program()).for_binding(bound);
            Self::kept_within(bound, &owners)
        }

        fn kept_within(expr: &TypedExpr, owners: &LiftedOwners<'_, '_>) -> Vec<&'static str> {
            let kept = (owners.keep_value(expr.span)).then(|| &Self::SOURCE[expr.span.range()]);
            (kept.into_iter())
                .chain(
                    (expr.children().into_iter())
                        .flat_map(|child| Self::kept_within(child, owners)),
                )
                .collect()
        }
    }

    #[test]
    fn a_field_read_through_two_borrows_keeps_the_value_that_they_borrow() {
        assert!(
            LiftingFixture::new()
                .kept_by_the_binding_of("through-a-borrow")
                .contains(&"(make-page name)")
        );
    }

    #[test]
    fn an_operand_that_reads_a_kept_value_is_kept_with_it() {
        assert_eq!(
            LiftingFixture::new().kept_by_the_binding_of("passed-on"),
            [
                "(title-of (ref (make-page name)))",
                "(ref (make-page name))",
                "(make-page name)"
            ]
        );
    }

    #[test]
    fn an_operand_without_a_temporary_is_not_kept() {
        assert!(
            LiftingFixture::new()
                .kept_by_the_binding_of("without-a-temporary")
                .is_empty()
        );
    }
}
