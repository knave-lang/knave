use super::copy_failure::CopyFailure;
use crate::core::{BindingArena, BindingKind, Expr, ExprKind, Leaf, StructExpr};
use crate::source::Span;
use crate::types::field_copies::CopiedRead;

pub(in crate::types::field_copies) struct ProblemCause<'d> {
    bindings: &'d BindingArena,
}

#[derive(Default)]
struct FormInputs {
    reads: Vec<Span>,
    uses_locals: bool,
}

impl<'d> ProblemCause<'d> {
    pub(in crate::types::field_copies) fn new(bindings: &'d BindingArena) -> Self {
        Self { bindings }
    }

    pub(in crate::types::field_copies) fn of<'c>(
        &self,
        failure: &CopyFailure<'c>,
    ) -> Option<&'c CopiedRead> {
        let body = failure.reader.value;
        let form = Self::innermost(body, failure.problem.primary().span())?;
        let read = if self.is_operand(form) {
            self.only_read(Self::enclosing(body, form.span())?)
        } else {
            self.only_read(form)
        };
        failure.copy.read_at(read?)
    }

    fn innermost(body: &Expr, span: Span) -> Option<&Expr> {
        Self::smallest(body, &|form| form.contains(span))
    }

    fn enclosing(body: &Expr, span: Span) -> Option<&Expr> {
        Self::smallest(body, &|form| form.contains(span) && form != span)
    }

    fn smallest<'e>(expr: &'e Expr, holds: &impl Fn(Span) -> bool) -> Option<&'e Expr> {
        let nested = (expr.children().into_iter()).filter_map(|child| Self::smallest(child, holds));
        let outer = holds(expr.span()).then_some(expr);
        outer
            .into_iter()
            .chain(nested)
            .min_by_key(|form| form.span().range().len())
    }

    fn only_read(&self, form: &Expr) -> Option<Span> {
        let inputs = self.inputs(form);
        match inputs.reads.as_slice() {
            [read] if !inputs.uses_locals => Some(*read),
            _ => None,
        }
    }

    fn is_operand(&self, form: &Expr) -> bool {
        self.inputs(form).reads.is_empty() || self.is_read(form)
    }

    fn inputs(&self, form: &Expr) -> FormInputs {
        let mut inputs = FormInputs::default();
        self.collect(form, &mut inputs);
        inputs
    }

    fn collect(&self, expr: &Expr, inputs: &mut FormInputs) {
        match expr.kind() {
            ExprKind::Leaf(Leaf::Var(name)) => {
                inputs.uses_locals |= self.bindings.get(*name).kind() == BindingKind::Local;
            }
            ExprKind::Struct(StructExpr::Field(_, label)) if self.is_read(expr) => {
                inputs.reads.push(label.span);
            }
            _ => {
                for child in expr.children() {
                    self.collect(child, inputs);
                }
            }
        }
    }

    fn is_read(&self, expr: &Expr) -> bool {
        matches!(expr.kind(), ExprKind::Struct(StructExpr::Field(value, _)) if self.is_local(value))
    }

    fn is_local(&self, value: &Expr) -> bool {
        matches!(value.kind(), ExprKind::Leaf(Leaf::Var(name))
            if self.bindings.get(*name).kind() == BindingKind::Local)
    }
}
