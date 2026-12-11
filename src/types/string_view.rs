use super::borrowed_items::ArgumentSite;
use super::checker::TypeChecker;
use super::forms::{ExpressionForm, InlineRust, TextViewing};
use super::passing::CalleePassing;
use super::ty::Type;
use super::typed::{TypedArgument, TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind};
use crate::diagnostic::Diagnostic;

impl TypeChecker {
    pub(super) fn view_closure_result(
        &mut self,
        mut body: TypedBlock,
        result: &Type,
        found: &Type,
    ) -> Result<TypedBlock, Diagnostic> {
        if !self.scope.is_inside_function() {
            return Ok(body);
        }
        if !self.string_views().closure_result_needs_view(result, found) {
            return Ok(body);
        }
        if let Some(TypedBodyItem::Expr(last)) = body.items.last_mut() {
            *last = self.viewed_text(last.clone())?;
        }
        Ok(body)
    }

    pub(super) fn view_borrowed_strings_beside_views(
        &mut self,
        positions: impl Iterator<Item = usize> + Clone,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        let Some(viewed) = (self.string_views()).strings_to_view_beside_views(positions, arguments)
        else {
            return Ok(());
        };
        for position in viewed {
            let argument = &mut arguments[position];
            argument.value = self.viewed_text(argument.value.clone())?;
        }
        Ok(())
    }
}

impl TextViewing for TypeChecker {
    fn viewed_text(&mut self, value: TypedExpr) -> Result<TypedExpr, Diagnostic> {
        let lent = LentText::of(self.unifier.resolve(&value.ty));
        let rows = &self.declarations.types().text_views;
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
            kind: TypedExprKind::Call(Box::new(view), vec![TypedArgument { value, borrow }]),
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
