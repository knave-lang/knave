use super::argument_view::ArgumentView;
use super::call_views::CallViews;
use super::group_borrows::GroupBorrows;
use super::group_views::GroupViews;
use super::tied_argument::TiedArgument;
use super::tied_call::TiedCall;
use super::tied_parameter::TiedParameter;
use super::viewed_values::ViewedValues;
use crate::types::{GenericId, TextViews, Type, TypedArgument};

pub struct TiedViews<'t, 'v> {
    viewed: &'t ViewedValues<'v>,
    rows: &'t TextViews,
}

impl<'t, 'v> TiedViews<'t, 'v> {
    pub fn new(viewed: &'t ViewedValues<'v>, rows: &'t TextViews) -> Self {
        Self { viewed, rows }
    }

    pub fn planned(&self, arguments: &[TypedArgument], declared: &[Type]) -> Option<CallViews> {
        let call = TiedCall {
            arguments,
            declared,
        };
        let mut views = CallViews::default();
        for generic in Self::generics_of(declared) {
            if let Some(group) = self.group_views(generic, call) {
                views.add(generic, group);
            }
        }
        (!views.is_empty()).then_some(views)
    }

    fn generics_of(declared: &[Type]) -> Vec<GenericId> {
        let mut generics = Vec::new();
        let mut waiting: Vec<&Type> = declared.iter().collect();
        while let Some(part) = waiting.pop() {
            match part {
                Type::Generic(generic) if !generics.contains(generic) => generics.push(*generic),
                _ => waiting.extend(part.parts()),
            }
        }
        generics
    }

    fn group_views(&self, generic: GenericId, call: TiedCall<'_>) -> Option<GroupViews> {
        let members = self.members(generic, call);
        if !Self::views_its_members(&members, call.declared, generic) {
            return None;
        }
        let borrows = GroupBorrows::new(&members, call, generic);
        let nodes = self.lent_views(&members, &borrows)?;
        let passed = if nodes.is_empty() {
            Vec::new()
        } else {
            borrows.passed()
        };
        Some(GroupViews { nodes, passed })
    }

    fn members(&self, generic: GenericId, call: TiedCall<'_>) -> Vec<(usize, TiedArgument)> {
        let TiedCall {
            arguments,
            declared,
        } = call;
        let mut members: Vec<(usize, TiedArgument)> = (declared.iter().zip(arguments).enumerate())
            .filter(|(_, (parameter, _))| parameter.mentions(generic))
            .map(|(position, (parameter, argument))| {
                let parameter = TiedParameter::new(parameter, generic);
                let member = TiedArgument::of(argument, parameter, self.viewed);
                (position, member)
            })
            .collect();
        if Self::share_one_type(&members, declared) {
            Self::lend_owned_text(&mut members, arguments);
        }
        members
    }

    fn views_its_members(
        members: &[(usize, TiedArgument)],
        declared: &[Type],
        generic: GenericId,
    ) -> bool {
        let viewed = members
            .iter()
            .any(|(_, member)| *member == TiedArgument::Viewed);
        let held = (members.iter())
            .any(|(_, member)| matches!(member, TiedArgument::Owned | TiedArgument::Untied));
        viewed && !held && !Self::lends_where_owned_text_is_due(members, declared, generic)
    }

    fn lends_where_owned_text_is_due(
        members: &[(usize, TiedArgument)],
        declared: &[Type],
        generic: GenericId,
    ) -> bool {
        let owned_at =
            |position: usize| TiedParameter::new(&declared[position], generic).is_owned();
        let lent_owned = (members.iter()).any(|(position, member)| {
            matches!(member, TiedArgument::Lent(_)) && owned_at(*position)
        });
        lent_owned && members.iter().any(|(position, _)| !owned_at(*position))
    }

    fn lent_views(
        &self,
        members: &[(usize, TiedArgument)],
        borrows: &GroupBorrows,
    ) -> Option<Vec<ArgumentView>> {
        (members.iter())
            .filter_map(|(position, member)| match member {
                TiedArgument::Lent(lent) => Some((*position, lent)),
                _ => None,
            })
            .map(|(position, lent)| {
                let row = self.rows.viewing(lent)?;
                Some(ArgumentView::new(position, row, borrows.of(position)))
            })
            .collect()
    }

    fn share_one_type(members: &[(usize, TiedArgument)], declared: &[Type]) -> bool {
        let mut types = members.iter().map(|(position, _)| &declared[*position]);
        types
            .next()
            .is_some_and(|first| types.all(|other| other == first))
    }

    fn lend_owned_text(members: &mut [(usize, TiedArgument)], arguments: &[TypedArgument]) {
        for (position, member) in members.iter_mut() {
            if *member == TiedArgument::Owned {
                *member = TiedArgument::Lent(Type::shared(arguments[*position].value.ty.clone()));
            }
        }
    }
}
