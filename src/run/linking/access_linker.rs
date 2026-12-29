use super::expression_linking::ExpressionLinking;
use crate::diagnostic::Diagnostic;
use crate::run::node::{Assignment, Node, Store};
use crate::run::problems::UninterpretedForm;
use crate::source::Span;
use crate::types::{Type, TypedArgument, TypedAssignment, TypedExpr, TypedExprKind};

pub struct AccessLinker<'l> {
    expressions: &'l mut dyn ExpressionLinking,
}

impl<'l> AccessLinker<'l> {
    pub fn new(expressions: &'l mut dyn ExpressionLinking) -> Self {
        Self { expressions }
    }

    pub fn link(&mut self, expr: &TypedExpr) -> Result<Node, Diagnostic> {
        match &expr.kind {
            TypedExprKind::Borrow(_, value) | TypedExprKind::Deref(value) => {
                self.expressions.link(value, &expr.ty)
            }
            TypedExprKind::Assign(assignment) => self.assignment(assignment, expr.span),
            TypedExprKind::Assoc(..) => {
                Err((self.expressions).refused(UninterpretedForm::MAP_UPDATE, expr.span))
            }
            TypedExprKind::TraitObject(..) => {
                Err((self.expressions).refused(UninterpretedForm::TRAIT_OBJECT, expr.span))
            }
            _ => unreachable!("the body linker links every other expression"),
        }
    }

    pub fn arguments(
        &mut self,
        arguments: &[TypedArgument],
        taken: &[Type],
    ) -> Result<Vec<Node>, Diagnostic> {
        (arguments.iter().zip(taken))
            .map(|(argument, taken)| self.expressions.link(&argument.value, taken))
            .collect()
    }

    fn assignment(&mut self, assignment: &TypedAssignment, span: Span) -> Result<Node, Diagnostic> {
        if !assignment.path.is_the_whole_place() {
            return Err((self.expressions).refused(UninterpretedForm::COLLECTION_WRITE, span));
        }
        let written = Self::written(assignment);
        Ok(Node::Store(Store::Assign(Box::new(Assignment {
            place: (self.expressions).link(&assignment.place().value, written)?,
            value: (self.expressions).link(&assignment.value().value, written)?,
        }))))
    }

    fn written(assignment: &TypedAssignment) -> &Type {
        (assignment.template.ty.parameters())
            .and_then(<[Type]>::last)
            .unwrap_or_else(|| unreachable!("a write is a call of its template with a value"))
    }
}
