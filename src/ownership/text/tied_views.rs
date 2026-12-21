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

    pub fn planned(&self, arguments: &[TypedArgument], declared: &[Type]) -> Option<CallViews> {
        let mut views = CallViews::default();
        for generic in Self::generics_of(declared) {
            if let Some(group) = self.group_views(generic, arguments, declared) {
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
        arguments: &[TypedArgument],
        declared: &[Type],
    ) -> Option<GroupViews> {
        let members: Vec<(usize, TiedArgument)> = (declared.iter().zip(arguments).enumerate())
            .filter(|(_, (parameter, _))| parameter.mentions(generic))
            .map(|(position, (parameter, argument))| {
                let parameter = TiedParameter {
                    declared: parameter,
                    generic,
                };
                let member = TiedArgument::of(argument, parameter, self.viewed);
                (position, member)
            })
            .collect();
        let viewed = members
            .iter()
            .any(|(_, member)| *member == TiedArgument::Viewed);
        let held = (members.iter())
            .any(|(_, member)| matches!(member, TiedArgument::Owned | TiedArgument::Untied));
        if !viewed || held {
            return None;
        }
        let call = TiedCall {
            arguments,
            declared,
        };
        let borrows = GroupBorrows::new(&members, call, generic);
        let nodes = (members.iter())
            .filter_map(|(position, member)| match member {
                TiedArgument::Lent(lent) => Some((*position, lent)),
                _ => None,
            })
            .map(|(position, lent)| {
                let row = self.rows.viewing(lent)?;
                Some(ArgumentView::new(position, row, borrows.of(position)))
            })
            .collect::<Option<Vec<_>>>()?;
        let passed = if nodes.is_empty() {
            Vec::new()
        } else {
            borrows.passed()
        };
        Some(GroupViews { nodes, passed })
    }
}
