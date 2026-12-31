use std::rc::Rc;

use super::access::FormContext;
use super::borrowed_items::ArgumentSite;
use super::forms::{ExpressionForm, InlineRust, TextViewing, UnknownResolution};
use super::passing::CalleePassing;
use super::ty::Type;
use super::typed::{TypedArgument, TypedExpr, TypedExprKind};
use crate::diagnostic::Diagnostic;

impl<C: FormContext> TextViewing for C {
    fn viewed_text(&mut self, value: TypedExpr) -> Result<TypedExpr, Diagnostic> {
        let lent = LentText::of(self.resolve(&value.ty));
        let rows = &self.declarations().types().text_views;
        let row = rows
            .viewing(&lent)
            .expect("the prelude views every lent text a checker views");
        let template = Rc::clone(row.template());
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
