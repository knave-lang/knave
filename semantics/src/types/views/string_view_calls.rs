use crate::diagnostic::Diagnostic;
use crate::types::forms::{
    BorrowedStringViews, ClosureResultViewing, FunctionFrames, StringViewRules, TextViewing,
};
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedBlock, TypedBodyItem};

pub(in crate::types) struct StringViewCalls<'c, C> {
    context: &'c mut C,
}

impl<'c, C> StringViewCalls<'c, C>
where
    C: FunctionFrames + StringViewRules + TextViewing,
{
    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(in crate::types) fn view_closure_result(
        &mut self,
        mut body: TypedBlock,
        result: &Type,
        found: &Type,
    ) -> Result<TypedBlock, Diagnostic> {
        if !self.context.is_inside_function() {
            return Ok(body);
        }
        if !(self.context.string_views()).closure_result_needs_view(result, found) {
            return Ok(body);
        }
        if let Some(TypedBodyItem::Expr(last)) = body.items.last_mut() {
            *last = self.context.viewed_text(last.clone())?;
        }
        Ok(body)
    }

    pub(in crate::types) fn view_borrowed_strings_beside_views(
        &mut self,
        positions: impl Iterator<Item = usize> + Clone,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        let Some(viewed) =
            (self.context.string_views()).strings_to_view_beside_views(positions, arguments)
        else {
            return Ok(());
        };
        for position in viewed {
            let argument = &mut arguments[position];
            argument.value = self.context.viewed_text(argument.value.clone())?;
        }
        Ok(())
    }
}

impl<C: FunctionFrames + StringViewRules + TextViewing> ClosureResultViewing for C {
    fn view_closure_result(
        &mut self,
        body: TypedBlock,
        result: &Type,
        found: &Type,
    ) -> Result<TypedBlock, Diagnostic> {
        StringViewCalls::new(self).view_closure_result(body, result, found)
    }
}

impl<C: FunctionFrames + StringViewRules + TextViewing> BorrowedStringViews for C {
    fn view_borrowed_strings_beside_views(
        &mut self,
        positions: impl Iterator<Item = usize> + Clone,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        StringViewCalls::new(self).view_borrowed_strings_beside_views(positions, arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::StringViewCalls;
    use crate::diagnostic::Diagnostic;
    use crate::types::forms::{FunctionFrames, StringViewRules, TextViewing};
    use crate::types::function_frame::FunctionFrame;
    use crate::types::passing::PassingFixture;
    use crate::types::ty::Type;
    use crate::types::typed::{TypedBlock, TypedBodyItem, TypedExpr};
    use crate::types::views::StringViews;

    struct ViewFixture {
        passing: PassingFixture,
        inside_function: bool,
    }

    impl ViewFixture {
        fn inside_a_function() -> Self {
            Self {
                passing: PassingFixture::new(),
                inside_function: true,
            }
        }

        fn outside_every_function() -> Self {
            Self {
                passing: PassingFixture::new(),
                inside_function: false,
            }
        }

        fn tail_borrowing_a_string(&mut self) -> TypedExpr {
            let tail = self.passing.local(Type::shared(PassingFixture::string()));
            let body = TypedBlock {
                items: vec![TypedBodyItem::Expr(tail)],
            };
            let result = Type::shared(PassingFixture::str());
            let found = Type::shared(PassingFixture::string());
            let viewed = StringViewCalls::new(self).view_closure_result(body, &result, &found);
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
            self.inside_function
        }
    }

    impl StringViewRules for ViewFixture {
        fn string_views(&self) -> StringViews<'_> {
            self.passing.string_views()
        }
    }

    impl TextViewing for ViewFixture {
        fn viewed_text(&mut self, value: TypedExpr) -> Result<TypedExpr, Diagnostic> {
            Ok(TypedExpr {
                ty: Type::shared(PassingFixture::str()),
                ..value
            })
        }
    }

    #[test]
    fn a_tail_borrowing_a_string_inside_a_function_is_viewed() {
        let viewed = ViewFixture::inside_a_function().tail_borrowing_a_string();
        assert_eq!(viewed.ty, Type::shared(PassingFixture::str()));
    }

    #[test]
    fn a_tail_outside_every_function_is_left_alone() {
        let viewed = ViewFixture::outside_every_function().tail_borrowing_a_string();
        assert_eq!(viewed.ty, Type::shared(PassingFixture::string()));
    }
}
