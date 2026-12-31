use crate::ownership::text::callee_scheme::CalleeScheme;
use crate::ownership::text::text_view_node::TextViewNode;
use crate::types::{Borrow, TextViews, Type, TypedArgument};

pub struct ComparedViews<'v> {
    rows: &'v TextViews,
}

impl<'v> ComparedViews<'v> {
    pub fn new(rows: &'v TextViews) -> Self {
        Self { rows }
    }

    pub fn compares(scheme: &CalleeScheme<'_>) -> bool {
        let Some(([Type::Generic(first), Type::Generic(second)], _)) = scheme.signature() else {
            return false;
        };
        let names = |generic, other| {
            (scheme.bounds().of(generic).into_iter())
                .any(|bound| bound.argument == Some(Type::Generic(other)))
        };
        names(*first, *second) || names(*second, *first)
    }

    pub fn place(&self, arguments: &mut [TypedArgument]) -> Option<TextViewNode> {
        let [first, second] = arguments else {
            return None;
        };
        self.view_beside(first, &second.value.ty)
            .or_else(|| self.view_beside(second, &first.value.ty))
    }

    fn view_beside(&self, argument: &mut TypedArgument, other: &Type) -> Option<TextViewNode> {
        let row = self.rows.viewing(&argument.value.ty)?;
        let held_inside = matches!(row.view(), Type::Named(..));
        if !held_inside || *row.view() != other.without_written_lifetimes() {
            return None;
        }
        let node = TextViewNode::new(row);
        argument.value = node.viewing(argument.value.clone());
        argument.borrow = Borrow::None;
        Some(node)
    }
}
