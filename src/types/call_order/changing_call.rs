use super::changed_arguments::ChangedArguments;
use crate::core::BindingId;
use crate::types::lent_places::LentPlaces;
use crate::types::passing::PassedCall;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct ChangingCall<'e> {
    arguments: &'e [TypedArgument],
    is_template: bool,
    lent: Vec<(usize, BindingId)>,
    last_read: usize,
    assigned_value: Option<(usize, &'e TypedArgument)>,
}

impl<'e> ChangingCall<'e> {
    pub(super) fn of(
        call: PassedCall<'e>,
        template: Option<&str>,
        changes: ChangedArguments<'_>,
    ) -> Option<Self> {
        if !call.arguments.iter().any(Self::names_a_getter) {
            return None;
        }
        let changed = changes.of(call);
        let lent = Self::fields_lent_through_a_getter(&changed);
        let assigned_value =
            template.and_then(|template| Self::value_assigned_by(template, call.arguments));
        let end = assigned_value.map_or(call.arguments.len(), |(position, _)| position);
        let last_read = Self::last_owner_read(&call.arguments[..end], &changed, &lent)?;
        Some(Self {
            arguments: call.arguments,
            is_template: template.is_some(),
            lent,
            last_read,
            assigned_value,
        })
    }

    fn fields_lent_through_a_getter(changed: &[(usize, &TypedExpr)]) -> Vec<(usize, BindingId)> {
        (changed.iter())
            .filter(|(_, place)| Self::calls_a_getter(place))
            .filter_map(|(position, place)| Some((*position, place.place_root()?)))
            .collect()
    }

    fn last_owner_read(
        arguments: &[TypedArgument],
        changed: &[(usize, &TypedExpr)],
        lent: &[(usize, BindingId)],
    ) -> Option<usize> {
        let is_changed = |position: usize| changed.iter().any(|(other, _)| *other == position);
        let reads_an_owner = |argument: &TypedArgument| {
            (lent.iter()).any(|(_, owner)| argument.value.mentions_local(*owner))
        };
        (arguments.iter().enumerate())
            .rposition(|(position, argument)| !is_changed(position) && reads_an_owner(argument))
    }

    fn names_a_getter(argument: &TypedArgument) -> bool {
        Self::calls_a_getter(ChangedArguments::place_of(argument))
    }

    pub fn calls_a_getter(place: &TypedExpr) -> bool {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &place.kind else {
            return false;
        };
        LentPlaces::reads_through_getter(&owner.ty) || Self::calls_a_getter(owner)
    }

    fn value_assigned_by(
        template: &str,
        arguments: &'e [TypedArgument],
    ) -> Option<(usize, &'e TypedArgument)> {
        let (value, places) = arguments.split_last()?;
        let assigns = template.ends_with(&format!(" = {{{}}}", places.len()));
        assigns.then_some((places.len(), value))
    }

    pub fn last_read(&self) -> usize {
        self.last_read
    }

    pub(super) fn assigned_value(&self) -> Option<(usize, &'e TypedArgument)> {
        self.assigned_value
    }

    pub(super) fn may_run_a_closure_early(&self) -> bool {
        self.is_template
    }

    pub(super) fn is_owner(&self, root: BindingId) -> bool {
        self.lent.iter().any(|(_, owner)| *owner == root)
    }

    fn lends_a_field(&self, position: usize) -> bool {
        self.lent.iter().any(|(lent, _)| *lent == position)
    }

    pub(super) fn read_first(&self) -> Vec<(usize, &'e TypedArgument)> {
        (self.arguments[..=self.last_read].iter().enumerate())
            .filter(|(position, _)| !self.lends_a_field(*position))
            .collect()
    }
}
