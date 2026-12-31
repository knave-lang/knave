use crate::diagnostic::Diagnostic;
use crate::types::access::FormContext;
use crate::types::collections::ArgumentSite;
use crate::types::forms::{ExpressionForm, InlineRust, TextViewing, UnknownResolution};
use crate::types::passing::CalleePassing;
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind};

impl<C: FormContext> TextViewing for C {
    fn viewed_text(&mut self, value: TypedExpr) -> Result<TypedExpr, Diagnostic> {
        let lent = LentText::of(self.resolve(&value.ty));
        let rows = &self.declarations().types().text_views;
        let template = (rows.template_viewing(&lent).cloned())
            .expect("the prelude views every lent text a checker views");
        let span = value.span;
        let view = InlineRust::new(&template, span).type_against(self, None)?;
        let Type::Function(_, parameters, result) = view.ty.clone() else {
            unreachable!("a text view's scheme is a function")
        };
        let site = ArgumentSite::first_of(&view);
        let borrow = CalleePassing::new(self).pass_call_argument(&site, &parameters[0], &value)?;
        Ok(TypedExpr {
            kind: TypedExprKind::Call(Box::new(view), vec![TypedArgument { value, borrow }].into()),
            ty: *result,
            span,
        })
    }
}

struct LentText;

impl LentText {
    fn of(value: Type) -> Type {
        match value {
            Type::Ref(..) => value,
            owned => Type::shared(owned),
        }
    }
}
