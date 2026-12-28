use super::argument_scope::ArgumentScope;
use super::argument_walk::ArgumentWalk;
use super::early_drop_searches::EarlyDropSearches;
use super::emitted_parameters::EmittedParameters;
use super::local_owners::LocalOwners;
use super::reached_value::ReachedValue;
use super::settled_questions::SettledQuestions;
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
            0 => self.temporary_beneath(0),
            typed => self.temporary_beneath(typed - self.unwritten_references_among(typed)),
        }
    }

    fn temporary_beneath(&self, copied_through: usize) -> Option<ReachedValue<'e>> {
        self.first_among(self.owners, copied_through)
    }

    fn first_among(
        &self,
        owners: LocalOwners<'w, 'b, 'p, 'e>,
        copied_through: usize,
    ) -> Option<ReachedValue<'e>> {
        let early_drops = EarlyDropSearches::new(owners.lenders);
        let settled = SettledQuestions::default();
        ArgumentWalk::new(owners, self.scope.drops(), (&early_drops, &settled))
            .first_temporary([self.source(copied_through)])
    }

    fn unwritten_references_among(&self, copied_through: usize) -> usize {
        let owners = LocalOwners {
            parameters: None,
            place: WalkPlace::UnwrittenReferences {
                bound: self.owners.place.bound(),
            },
            ..self.owners
        };
        usize::from(self.first_among(owners, copied_through).is_some())
    }

    fn source(&self, copied_through: usize) -> ResultSource<'e> {
        self.scope.kept_by(self.parameter, copied_through)
    }
}
