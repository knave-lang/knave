use crate::core::PrimitiveType;
use crate::ownership::text::meetings::lone_variables::LoneVariables;
use crate::ownership::text::text_view_node::TextViewNode;
use crate::types::{Borrow, TextViews, Type, TypedArgument, TypedExpr};

pub struct MeetingViews<'v> {
    rows: &'v TextViews,
}

impl<'v> MeetingViews<'v> {
    pub fn new(rows: &'v TextViews) -> Self {
        Self { rows }
    }

    pub fn place(
        &self,
        (callee, declared): (&TypedExpr, Option<&[Type]>),
        receivers: usize,
        arguments: &mut [TypedArgument],
    ) -> Vec<TextViewNode> {
        let Type::Function(_, wanted, _) = &callee.ty else {
            return Vec::new();
        };
        let lone = LoneVariables::of(callee);
        (arguments.iter_mut().zip(wanted).enumerate())
            .skip(receivers)
            .filter(|(position, _)| !lone.are_lent_at(*position))
            .filter(|(position, (argument, _))| {
                Self::holds_text_inside(argument) || Self::cannot_coerce(declared, *position)
            })
            .filter_map(|(_, (argument, wanted))| self.view(argument, wanted))
            .collect()
    }

    pub fn place_query(
        &self,
        template: &Type,
        (position, query): (usize, &mut TypedArgument),
    ) -> Option<TextViewNode> {
        let wanted = template.parameters()?.get(position)?;
        self.view(query, wanted)
    }

    fn holds_text_inside(argument: &TypedArgument) -> bool {
        matches!(argument.value.ty, Type::Named(..))
    }

    fn cannot_coerce(declared: Option<&[Type]>, position: usize) -> bool {
        declared.is_none_or(|parameters| {
            (parameters.get(position)).is_some_and(|parameter| !parameter.is_concrete())
        })
    }

    fn view(&self, argument: &mut TypedArgument, wanted: &Type) -> Option<TextViewNode> {
        let held = Self::lent(&argument.value.ty);
        let row = self.rows.viewing(&held)?;
        let extra = Self::layers_around(row.view(), &wanted.without_written_lifetimes())?;
        let node = TextViewNode::new(row);
        argument.value = node.viewing(argument.value.clone());
        argument.borrow = match extra {
            0 if Self::holds_text_inside(argument) => argument.borrow,
            0 => Borrow::None,
            _ => Borrow::Shared,
        };
        Some(node)
    }

    fn lent(held: &Type) -> Type {
        match held {
            Type::Primitive(PrimitiveType::String) => Type::shared(held.clone()),
            _ => held.without_written_lifetimes(),
        }
    }

    fn layers_around(view: &Type, wanted: &Type) -> Option<usize> {
        match wanted {
            _ if wanted == view => Some(0),
            Type::Ref(_, inner) => Self::layers_around(view, inner).map(|layers| layers + 1),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MeetingViews;
    use crate::types::Type;

    #[test]
    fn each_reference_around_a_view_is_a_layer() {
        let view = Type::str_ref();
        let twice = Type::shared(Type::shared(view.clone()));
        assert_eq!(MeetingViews::layers_around(&view, &view), Some(0));
        assert_eq!(MeetingViews::layers_around(&view, &twice), Some(2));
        assert_eq!(MeetingViews::layers_around(&twice, &view), None);
    }
}
