use rustc_hash::FxHashSet;

use super::argument_view::ArgumentView;
use super::call_views::CallViews;
use super::group_borrows::GroupBorrows;
use super::group_views::GroupViews;
use super::tied_argument::TiedArgument;
use super::tied_call::TiedCall;
use super::tied_parameter::TiedParameter;
use crate::core::BindingId;
use crate::types::{GenericId, TextViews, Type, TypedArgument};

pub struct TiedViews<'v> {
    viewed: &'v FxHashSet<BindingId>,
    rows: &'v TextViews,
}

impl<'v> TiedViews<'v> {
    pub fn new(viewed: &'v FxHashSet<BindingId>, rows: &'v TextViews) -> Self {
        Self { viewed, rows }
    }

    pub fn planned(
        &self,
        arguments: &[TypedArgument],
        declared: &[Type],
        viewing_owned_text: &[GenericId],
    ) -> Option<CallViews> {
        let call = TiedCall {
            arguments,
            declared,
        };
        let mut views = CallViews::default();
        for generic in Self::generics_of(declared) {
            if let Some(group) = self.group_views(generic, call, viewing_owned_text) {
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

    fn group_views(
        &self,
        generic: GenericId,
        call: TiedCall<'_>,
        viewing_owned_text: &[GenericId],
    ) -> Option<GroupViews> {
        let members = self.members(generic, call, viewing_owned_text);
        if !Self::views_its_members(&members) {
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

    fn members(
        &self,
        generic: GenericId,
        call: TiedCall<'_>,
        viewing_owned_text: &[GenericId],
    ) -> Vec<(usize, TiedArgument)> {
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
        if viewing_owned_text.contains(&generic) && Self::share_one_type(&members, declared) {
            Self::lend_owned_text(&mut members, arguments);
        }
        members
    }

    fn views_its_members(members: &[(usize, TiedArgument)]) -> bool {
        let viewed = members
            .iter()
            .any(|(_, member)| *member == TiedArgument::Viewed);
        let held = (members.iter())
            .any(|(_, member)| matches!(member, TiedArgument::Owned | TiedArgument::Untied));
        viewed && !held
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
