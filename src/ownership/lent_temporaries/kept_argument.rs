use super::argument_scope::ArgumentScope;
use super::argument_walk::ArgumentWalk;
use super::emitted_parameters::EmittedParameters;
use super::local_owners::LocalOwners;
use super::passed::Passed;
use super::reached_value::ReachedValue;
use super::walk_place::WalkPlace;
use crate::ownership::result_source::ResultSource;
use crate::types::TypedBinder;

pub(super) struct KeptArgument<'w, 'b, 'p, 'e> {
    owners: LocalOwners<'w, 'b, 'p, 'e>,
    scope: &'w ArgumentScope<'b, 'p, 'e>,
    parameter: &'w TypedBinder,
}

impl<'w, 'b, 'p, 'e> KeptArgument<'w, 'b, 'p, 'e> {
    pub(super) fn new(
        owners: LocalOwners<'w, 'b, 'p, 'e>,
        scope: &'w ArgumentScope<'b, 'p, 'e>,
        parameter: &'w TypedBinder,
    ) -> Self {
        Self {
            owners,
            scope,
            parameter,
        }
    }

    pub(super) fn temporary(&self, emitted: &EmittedParameters<'p>) -> Option<ReachedValue<'e>> {
        let argument = self.scope.argument();
        match emitted.references_copied_through(argument, self.parameter) {
            0 if emitted.coerces_to_text(argument, self.parameter) => self.temporary_of_text(),
            0 => self.temporary_beneath(0),
            typed => self.temporary_beneath(typed - self.unwritten_references_among(typed)),
        }
    }

    fn temporary_of_text(&self) -> Option<ReachedValue<'e>> {
        let owners = LocalOwners {
            place: WalkPlace::CallTakingText(self.scope.argument_locals()),
            ..self.owners
        };
        ArgumentWalk::among(owners, self.scope.drops())
            .passing(Passed::ToText)
            .reached_through(&self.source(0))
    }

    fn temporary_beneath(&self, copied_through: usize) -> Option<ReachedValue<'e>> {
        ArgumentWalk::among(self.owners, self.scope.drops())
            .first_temporary([self.source(copied_through)])
    }

    fn unwritten_references_among(&self, copied_through: usize) -> usize {
        let owners = LocalOwners {
            parameters: None,
            place: WalkPlace::UnwrittenReferences,
            ..self.owners
        };
        let read = ArgumentWalk::among(owners, self.scope.drops())
            .reached_through(&self.source(copied_through));
        usize::from(read.is_some())
    }

    fn source(&self, copied_through: usize) -> ResultSource<'e> {
        self.scope.kept_by(self.parameter, copied_through)
    }
}
