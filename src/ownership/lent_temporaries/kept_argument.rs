use super::argument_scope::ArgumentScope;
use super::argument_walk::ArgumentWalk;
use super::emitted_parameters::EmittedParameters;
use super::local_owners::LocalOwners;
use super::memory::Memory;
use super::reached_value::ReachedValue;
use super::unwritten_references::UnwrittenReferences;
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

    pub(super) fn temporary(
        &self,
        emitted: &EmittedParameters<'p>,
        memory: &impl Memory,
    ) -> Option<ReachedValue<'e>> {
        let argument = self.scope.argument();
        match emitted.references_copied_through(argument, self.parameter) {
            0 => self.temporary_beneath(0, memory),
            typed => {
                let unwritten = self.unwritten_references_among(typed, &memory.of_another_walk());
                self.temporary_beneath(typed - unwritten, memory)
            }
        }
    }

    fn temporary_beneath(
        &self,
        copied_through: usize,
        memory: &impl Memory,
    ) -> Option<ReachedValue<'e>> {
        ArgumentWalk::new(self.owners, self.scope.drops(), memory)
            .first_temporary([self.source(copied_through)])
    }

    fn unwritten_references_among(&self, copied_through: usize, memory: &impl Memory) -> usize {
        let reads = self.owners.reads_in(self.scope.drops());
        UnwrittenReferences::new(reads, memory).count_from(self.source(copied_through))
    }

    fn source(&self, copied_through: usize) -> ResultSource<'e> {
        self.scope.kept_by(self.parameter, copied_through)
    }
}
