use super::expression_linking::ExpressionLinking;
use crate::core::ReferenceKind;
use crate::diagnostic::Diagnostic;
use crate::run::node::{Access, Assignment, Node, Store};
use crate::run::problems::UninterpretedForm;
use crate::source::Span;
use crate::types::{
    AssignmentPath, Borrow, Type, TypedArgument, TypedAssignment, TypedExpr, TypedExprKind,
};

pub struct AccessLinker<'l> {
    expressions: &'l mut dyn ExpressionLinking,
}

impl<'l> AccessLinker<'l> {
    pub fn new(expressions: &'l mut dyn ExpressionLinking) -> Self {
        Self { expressions }
    }

    pub fn link(&mut self, expr: &TypedExpr) -> Result<Node, Diagnostic> {
        match &expr.kind {
            TypedExprKind::Borrow(kind, value) => self.borrowed(*kind, value),
            TypedExprKind::Deref(value) => self.dereferenced(value, &expr.ty),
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

    pub fn argument(&mut self, argument: &TypedArgument) -> Result<Node, Diagnostic> {
        let node = self.expressions.link(&argument.value)?;
        Ok(match argument.borrow {
            Borrow::Mutable => Node::Access(Access::Borrow(Box::new(node))),
            Borrow::Deref(_) => Node::Access(Access::Read(Box::new(node))),
            _ => node,
        })
    }

    fn borrowed(&mut self, kind: ReferenceKind, value: &TypedExpr) -> Result<Node, Diagnostic> {
        let value = self.expressions.link(value)?;
        Ok(match kind {
            ReferenceKind::Shared => value,
            ReferenceKind::Mutable => Node::Access(Access::Borrow(Box::new(value))),
        })
    }

    fn dereferenced(&mut self, value: &TypedExpr, ty: &Type) -> Result<Node, Diagnostic> {
        let value = self.expressions.link(value)?;
        Ok(match ty {
            Type::Mut(..) => value,
            _ => Node::Access(Access::Read(Box::new(value))),
        })
    }

    fn assignment(&mut self, assignment: &TypedAssignment, span: Span) -> Result<Node, Diagnostic> {
        if assignment.path != AssignmentPath::Whole {
            return Err((self.expressions).refused(UninterpretedForm::COLLECTION_WRITE, span));
        }
        Ok(Node::Store(Store::Assign(Box::new(Assignment {
            place: self.expressions.link(&assignment.place().value)?,
            value: self.argument(assignment.value())?,
        }))))
    }
}
