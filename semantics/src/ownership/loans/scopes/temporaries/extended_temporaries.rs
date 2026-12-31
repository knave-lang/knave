use super::lasting_temporary::{LastingTemporary, TemporaryStorage};
use crate::core::{TemplateExpression, UnaryOperator};
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::loan_rules::LoanRules;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope, TemporaryValue};
use crate::types::{Borrow, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct ExtendedTemporaries<'r, 'e> {
    rules: &'r LoanRules<'r>,
    found: Vec<LastingTemporary<'e>>,
}

impl<'r, 'e> ExtendedTemporaries<'r, 'e> {
    pub fn of(value: &'e TypedExpr, rules: &'r LoanRules<'r>) -> Vec<LastingTemporary<'e>> {
        let mut search = Self {
            rules,
            found: Vec::new(),
        };
        if rules.borrow_holding_types().include(&value.ty) {
            search.bound(value);
        }
        search.found
    }

    pub fn of_argument(
        argument: &'e TypedArgument,
        rules: &'r LoanRules<'r>,
    ) -> Vec<LastingTemporary<'e>> {
        if !matches!(argument.borrow, Borrow::Shared | Borrow::Mutable) {
            return Self::of(&argument.value, rules);
        }
        let mut search = Self {
            rules,
            found: Vec::new(),
        };
        search.borrowed(&argument.value);
        search.found
    }

    fn bound(&mut self, value: &'e TypedExpr) {
        match &value.kind {
            TypedExprKind::Borrow(_, borrowed) => self.borrowed(borrowed),
            TypedExprKind::Struct(TypedStructExpr::Field(..))
                if value.ty.is_reference()
                    && !(self.rules.values().fields()).copies_a_reference(value) =>
            {
                self.place(LoanPlace::owner_at_the_root(value));
            }
            _ => match PassedCall::of(value) {
                Some(call) => self.templates(call, |search, expression| {
                    search.bound_template(expression, call.arguments);
                }),
                None => LendingExpression::new(value)
                    .for_each_loan(TemporaryScope::Binding, |loan| self.take(loan)),
            },
        }
    }

    fn take(&mut self, loan: Loan<'e>) {
        if let Loan::Operand(value, TemporaryScope::Binding) = loan {
            self.bound(value);
        }
    }

    fn borrowed(&mut self, value: &'e TypedExpr) {
        self.place(LoanPlace::owner_at_the_root(value));
        self.bound(value);
    }

    fn place(&mut self, root: &'e TypedExpr) {
        if TemporaryValue::is_built_by(root) {
            self.found.push(LastingTemporary {
                value: root,
                storage: TemporaryStorage::Unnamed,
            });
        }
        match &root.kind {
            TypedExprKind::Borrow(_, borrowed) => self.borrowed(borrowed),
            TypedExprKind::Deref(reference) => self.read_back(reference),
            _ => {
                if let Some(call) = PassedCall::of(root) {
                    self.templates(call, |search, expression| {
                        search.template_place(expression, call.arguments);
                    });
                }
            }
        }
    }

    fn read_back(&mut self, reference: &'e TypedExpr) {
        if let TypedExprKind::Borrow(_, borrowed) = &reference.kind {
            self.borrowed(borrowed);
        }
    }

    fn templates(
        &mut self,
        call: PassedCall<'e>,
        mut search: impl FnMut(&mut Self, &TemplateExpression<'_>),
    ) {
        let rules = self.rules;
        (rules.drops().places()).for_each_expression(call, |expression| search(self, expression));
    }

    fn bound_template(
        &mut self,
        expression: &TemplateExpression<'_>,
        arguments: &'e [TypedArgument],
    ) {
        match expression.unwrapped() {
            TemplateExpression::Placeholder(position) => {
                if let Some(argument) = arguments.get(*position) {
                    self.bound_argument(argument);
                }
            }
            TemplateExpression::Reference { value, .. } => {
                self.template_place(value, arguments);
                self.bound_template(value, arguments);
            }
            TemplateExpression::Tuple(parts) | TemplateExpression::Array(parts) => {
                for part in parts {
                    self.bound_template(part, arguments);
                }
            }
            _ => {}
        }
    }

    fn bound_argument(&mut self, argument: &'e TypedArgument) {
        if matches!(argument.borrow, Borrow::Shared | Borrow::Mutable) {
            self.borrowed(&argument.value);
        } else {
            self.bound(&argument.value);
        }
    }

    fn template_place(
        &mut self,
        expression: &TemplateExpression<'_>,
        arguments: &'e [TypedArgument],
    ) {
        match expression.unwrapped() {
            TemplateExpression::Placeholder(position) => {
                if let Some(argument) = arguments.get(*position) {
                    self.place(LoanPlace::owner_at_the_root(&argument.value));
                }
            }
            TemplateExpression::Field(owner)
            | TemplateExpression::Index(owner, _)
            | TemplateExpression::Reference { value: owner, .. }
            | TemplateExpression::Unary(UnaryOperator::Dereference, owner) => {
                self.template_place(owner, arguments);
            }
            _ => {}
        }
    }
}
