use super::borrowed_items::ArgumentSite;
use super::forms::{CalleePassings, FunctionFrames, GlobalReferences, StringViewRules};
use super::ty::Type;
use super::typed::{TypedArgument, TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub(super) struct ClosureResultViews<'c, C> {
    context: &'c mut C,
}

impl<'c, C> ClosureResultViews<'c, C>
where
    C: FunctionFrames + StringViewRules + GlobalReferences + CalleePassings,
{
    pub(super) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(super) fn view_closure_result(
        &mut self,
        mut body: TypedBlock,
        result: &Type,
        found: &Type,
    ) -> Result<TypedBlock, Diagnostic> {
        if !self.context.is_inside_function() {
            return Ok(body);
        }
        let Some(view) = (self.context.string_views()).view_for_closure_result(result, found)
        else {
            return Ok(body);
        };
        if let Some(TypedBodyItem::Expr(last)) = body.items.last_mut() {
            *last = self.call_string_view(view, last.clone())?;
        }
        Ok(body)
    }

    pub(super) fn view_borrowed_strings_beside_views(
        &mut self,
        positions: impl Iterator<Item = usize> + Clone,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        let Some(viewed) =
            (self.context.string_views()).strings_to_view_beside_views(positions, arguments)
        else {
            return Ok(());
        };
        for position in viewed.positions {
            let argument = &mut arguments[position];
            argument.value = self.call_string_view(viewed.view, argument.value.clone())?;
        }
        Ok(())
    }

    fn call_string_view(
        &mut self,
        view: BindingId,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let span = value.span;
        let ty = self.context.global_type(view);
        let Type::Function(_, parameters, result) = &ty else {
            unreachable!("the string view is a function")
        };
        let (parameter, result) = (parameters[0].clone(), result.as_ref().clone());
        let callee = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Global(view)),
            ty,
            span,
        };
        let site = ArgumentSite::first_of(&callee);
        let borrow = (self.context).pass_call_argument(&site, &parameter, &value)?;
        Ok(TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), vec![TypedArgument { value, borrow }]),
            ty: result,
            span,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ClosureResultViews;
    use crate::core::BindingId;
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::ClosureKind;
    use crate::types::borrowed_items::ArgumentSite;
    use crate::types::forms::{CalleePassings, FunctionFrames, GlobalReferences, StringViewRules};
    use crate::types::function_frame::FunctionFrame;
    use crate::types::passing::PassingFixture;
    use crate::types::string_views::StringViews;
    use crate::types::ty::Type;
    use crate::types::typed::{Borrow, TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind};

    struct ViewFixture {
        passing: PassingFixture,
        view: BindingId,
        passed: Borrow,
    }

    impl ViewFixture {
        fn passing_as(passed: Borrow) -> Self {
            let passing = PassingFixture::new();
            let view = passing.view_binding();
            Self {
                passing,
                view,
                passed,
            }
        }

        fn view_tail_borrowing_a_string(&mut self) -> TypedExpr {
            let tail = self.passing.local(Type::shared(PassingFixture::string()));
            let body = TypedBlock {
                items: vec![TypedBodyItem::Expr(tail)],
            };
            let result = Type::shared(PassingFixture::str());
            let found = Type::shared(PassingFixture::string());
            let viewed = ClosureResultViews::new(self).view_closure_result(body, &result, &found);
            match viewed.expect("the view passes").items.pop() {
                Some(TypedBodyItem::Expr(tail)) => tail,
                _ => unreachable!("the body ends in an expression"),
            }
        }
    }

    impl FunctionFrames for ViewFixture {
        fn within_frame<T>(
            &mut self,
            _frame: FunctionFrame,
            body: impl FnOnce(&mut Self) -> T,
        ) -> T {
            body(self)
        }

        fn is_inside_function(&self) -> bool {
            true
        }
    }

    impl StringViewRules for ViewFixture {
        fn string_views(&self) -> StringViews<'_> {
            self.passing.string_views(Some(self.view))
        }
    }

    impl GlobalReferences for ViewFixture {
        fn is_unchecked(&self, _binding: BindingId) -> bool {
            false
        }

        fn selfless_method_problem(
            &self,
            _binding: BindingId,
            _name: &str,
            _span: Span,
        ) -> Option<Diagnostic> {
            None
        }

        fn global_type(&mut self, _binding: BindingId) -> Type {
            let parameters = vec![Type::shared(PassingFixture::string())];
            let result = Type::shared(PassingFixture::str());
            Type::Function(ClosureKind::Fn, parameters, Box::new(result))
        }
    }

    impl CalleePassings for ViewFixture {
        fn pass_call_argument(
            &mut self,
            _site: &ArgumentSite<'_>,
            _parameter: &Type,
            _value: &TypedExpr,
        ) -> Result<Borrow, Diagnostic> {
            Ok(self.passed)
        }
    }

    #[test]
    fn a_viewed_tail_passes_its_string_as_the_view_takes_it() {
        let viewed = ViewFixture::passing_as(Borrow::Shared).view_tail_borrowing_a_string();
        let TypedExprKind::Call(_, arguments) = viewed.kind else {
            panic!("the tail calls the view");
        };
        assert_eq!(arguments[0].borrow, Borrow::Shared);
    }
}
