use crate::diagnostic::Diagnostic;
use crate::types::fields::AccessPath;
use crate::types::forms::{PlaceWrites, SyntheticCall, SyntheticCalls};
use crate::types::typed::{TypedAssignment, TypedExpr, TypedExprKind};

impl<C: SyntheticCalls> PlaceWrites for C {
    fn type_place_write(
        &mut self,
        call: SyntheticCall<'_>,
        path: AccessPath<usize>,
    ) -> Result<TypedExpr, Diagnostic> {
        let written = self.type_synthetic_call(call)?;
        let TypedExprKind::Call(template, arguments) = written.kind else {
            unreachable!("a synthetic call types as a call")
        };
        Ok(TypedExpr {
            kind: TypedExprKind::Assign(Box::new(TypedAssignment::new(
                path,
                *template,
                arguments.into(),
            ))),
            ty: written.ty,
            span: written.span,
        })
    }
}
