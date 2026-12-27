use super::SharedGroup;
use super::changed_fields::ChangedFields;
use super::written_mut_blame::WrittenMutBlame;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::bounds::{BoundOrigin, BoundOrigins};
use crate::types::expectation::Expectation;
use crate::types::forms::{
    BorrowedStringViews, CalleePassings, ChangedParameters, Obligations, PendingBorrows,
    PlaceReads, ShallowResolution, SharedPassingRules, TypeFitting, UnknownResolution,
};
use crate::types::group_depths::GroupDepths;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr};

pub(in crate::types) struct SharedArguments<'c, 'e, C> {
    context: &'c mut C,
    callee: Option<&'e TypedExpr>,
}

impl<'c, 'e, C> SharedArguments<'c, 'e, C>
where
    C: SharedPassingRules
        + CalleePassings
        + ChangedParameters
        + Obligations
        + PendingBorrows
        + ShallowResolution
        + BorrowedStringViews
        + TypeFitting
        + PlaceReads
        + UnknownResolution,
{
    pub(in crate::types) fn new(context: &'c mut C, callee: Option<&'e TypedExpr>) -> Self {
        Self { context, callee }
    }

    pub(in crate::types) fn pass(
        &mut self,
        groups: &[SharedGroup],
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        for group in groups {
            self.pass_shared(group, arguments)?;
        }
        Ok(())
    }

    fn pass_shared(
        &mut self,
        group: &SharedGroup,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        if (self.context.shared_variable_group(group, self.callee)).passes_as_written(arguments) {
            return self.pass_each(group, arguments);
        }
        let changed =
            ChangedFields::new(self.context, self.callee).type_changed_in(group, arguments);
        if let Some(changed) = changed {
            return self.pass_beside_changed_field(&changed, group, arguments);
        }
        if group.is_linked() && self.try_as_written(group, arguments)? {
            return Ok(());
        }
        self.pass_group(group, arguments)
    }

    fn pass_beside_changed_field(
        &mut self,
        changed: &Type,
        group: &SharedGroup,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        self.context.note_changed_field(changed);
        for member in group.members() {
            let span = arguments[member.positions[0]].value.span;
            self.context
                .fit(Expectation::plain(changed), &Type::Var(member.var), span)?;
        }
        for position in group.positions() {
            let argument = &mut arguments[position];
            argument.borrow = self.borrow_beside_changed_field(changed, position, argument)?;
        }
        Ok(())
    }

    fn borrow_beside_changed_field(
        &mut self,
        changed: &Type,
        position: usize,
        argument: &TypedArgument,
    ) -> Result<Borrow, Diagnostic> {
        let value = &argument.value;
        let fields = ChangedFields::new(self.context, self.callee);
        if let Some(also_changed) = fields.type_changed_at(position, value) {
            return self
                .context
                .fit(Expectation::plain(changed), &also_changed, value.span)
                .map(|()| Borrow::Mutable);
        }
        if let Some(copied) = fields.type_copied_from(value) {
            return self.copy_through_borrow(changed, &copied, value.span);
        }
        if let Some(copied) = self.context.pending_referent(&value.ty) {
            self.context
                .fit(Expectation::plain(changed), &copied, value.span)?;
        }
        let site = ArgumentSite::of(self.callee, position);
        self.context.pass_call_argument(&site, changed, value)
    }

    fn copy_through_borrow(
        &mut self,
        changed: &Type,
        copied: &Type,
        span: Span,
    ) -> Result<Borrow, Diagnostic> {
        self.context
            .fit(Expectation::plain(changed), copied, span)?;
        let copied_here = BoundOrigins::of(BoundOrigin::BorrowCopied(span));
        self.context.require_copy(changed, copied_here);
        Ok(Borrow::Deref(1))
    }

    fn try_as_written(
        &mut self,
        group: &SharedGroup,
        arguments: &mut [TypedArgument],
    ) -> Result<bool, Diagnostic> {
        let Some(assignment) = self
            .context
            .shared_variable_group(group, self.callee)
            .written_assignment(arguments)
        else {
            return Ok(false);
        };
        for member in group.members() {
            let span = arguments[member.positions[0]].value.span;
            let found = assignment[&member.var].clone();
            self.context
                .fit(Expectation::plain(&Type::Var(member.var)), &found, span)?;
            for position in &member.positions {
                arguments[*position].borrow = Borrow::None;
            }
        }
        Ok(true)
    }

    fn pass_group(
        &mut self,
        group: &SharedGroup,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        let rules = self.context.shared_variable_group(group, self.callee);
        let depths = rules.depths(arguments);
        if rules.leaves_referent_to_each(&depths) {
            return self.pass_each(group, arguments);
        }
        let referent = self.unify_referents(&depths, arguments)?;
        let target = (self.context.shared_variable_group(group, self.callee))
            .target_depth(&referent, &depths);
        let span = arguments[depths.first().position].value.span;
        let chosen = target.wrap(referent);
        for member in group.members() {
            self.context
                .fit(Expectation::plain(&Type::Var(member.var)), &chosen, span)?;
        }
        let passing = self.context.shared_member_passing(self.callee);
        for argument in depths.arguments() {
            let at = argument.position;
            let borrow = target.borrow_from(argument.depth);
            arguments[at].borrow =
                passing.dereference_where_rust_borrows(at, borrow, &arguments[at]);
        }
        Ok(())
    }

    fn pass_each(
        &mut self,
        group: &SharedGroup,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        let root = group.root();
        let span = arguments[group.positions().next().expect("a group has a position")]
            .value
            .span;
        for member in group.members() {
            self.context.fit(
                Expectation::plain(&Type::Var(root)),
                &Type::Var(member.var),
                span,
            )?;
        }
        (self.context).view_borrowed_strings_beside_views(group.positions(), arguments)?;
        let shared = Type::Var(root);
        let order =
            (self.context.shared_member_passing(self.callee)).order(group, &shared, arguments);
        for position in order {
            self.pass_member(position, &shared, &mut arguments[position])
                .map_err(|diagnostic| {
                    WrittenMutBlame::new(group, arguments).blame(position, diagnostic)
                })?;
        }
        Ok(())
    }

    fn pass_member(
        &mut self,
        position: usize,
        shared: &Type,
        argument: &mut TypedArgument,
    ) -> Result<(), Diagnostic> {
        let passing = self.context.shared_member_passing(self.callee);
        match passing.template_place(position, shared, &argument.value) {
            Some(place) => {
                let place = place.clone();
                self.pass_template_borrow(shared, place, argument)
            }
            None => {
                let borrow = self.context.pass_call_argument(
                    &ArgumentSite::of(self.callee, position),
                    shared,
                    &argument.value,
                )?;
                argument.borrow = (self.context.shared_member_passing(self.callee))
                    .dereference_where_rust_borrows(position, borrow, argument);
                Ok(())
            }
        }
    }

    fn pass_template_borrow(
        &mut self,
        shared: &Type,
        place: TypedExpr,
        argument: &mut TypedArgument,
    ) -> Result<(), Diagnostic> {
        let written = self.context.read_type(&place);
        self.context
            .fit(Expectation::plain(shared), &written, place.span)?;
        *argument = TypedArgument {
            value: place,
            borrow: Borrow::Shared,
        };
        Ok(())
    }

    fn unify_referents(
        &mut self,
        depths: &GroupDepths,
        arguments: &[TypedArgument],
    ) -> Result<Type, Diagnostic> {
        let referent = depths.first().resolved.innermost_referent().clone();
        for argument in depths.arguments().iter().skip(1) {
            let span = arguments[argument.position].value.span;
            let found = argument.resolved.innermost_referent();
            self.context
                .fit(Expectation::plain(&referent), found, span)?;
        }
        Ok(self.context.resolve(&referent))
    }
}
