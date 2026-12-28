use super::check_round::CheckRound;
use super::checked_program_owners::CheckedProgramOwners;
use super::declarations::DeclaredGenerics;
use super::field_copies::FieldCopies;
use super::fields::{FieldReaders, PossiblyPrivateRead};
use super::open_round_end::OpenRoundEnd;
use super::ownership_facts::OwnershipFacts;
use super::pending_checks::PendingChecks;
use super::settlement::RoundFailure;
use super::typed::{TypedModule, TypedProgram};
use crate::expand::Program;

pub(super) struct CheckedProgramAssembly {
    owners: CheckedProgramOwners,
    copies: FieldCopies,
}

impl CheckedProgramAssembly {
    pub(super) fn new(owners: CheckedProgramOwners, copies: FieldCopies) -> Self {
        Self { owners, copies }
    }

    pub(super) fn assemble(
        mut self,
        modules: Vec<TypedModule>,
        program: &Program,
        mut open: OpenRoundEnd,
    ) -> CheckRound {
        let possibly_private_reads = std::mem::take(&mut open.possibly_private_reads);
        let failure = self.take_failure(open);
        if !FieldReaders::may_exist(&self.owners.declarations)
            && let Some(failure) = failure
        {
            return CheckRound::Failed(failure.alone());
        }
        let typed = Box::new(self.typed_program(modules, program, possibly_private_reads));
        match failure {
            Some(failure) => CheckRound::FailedWithProgram(failure, typed),
            None => CheckRound::Checked(typed),
        }
    }

    fn take_failure(&mut self, open: OpenRoundEnd) -> Option<RoundFailure> {
        let reported = std::mem::take(&mut self.owners.reports.diagnostics).distinct();
        RoundFailure::fails(&reported, &open).then(|| {
            let mut trailing = std::mem::take(&mut self.owners.records.unnameable_types);
            trailing.extend(std::mem::take(&mut self.owners.reports.warnings));
            RoundFailure::new(reported, open, trailing)
        })
    }

    fn typed_program(
        self,
        modules: Vec<TypedModule>,
        program: &Program,
        possibly_private_reads: Vec<PossiblyPrivateRead>,
    ) -> TypedProgram {
        let owners = self.owners;
        let generics = DeclaredGenerics::from(owners.generics);
        TypedProgram {
            modules,
            entry: program.entry.module,
            entry_function: program.entry.function,
            bindings: owners.bindings,
            macros: owners.records.macros,
            declarations: owners.declarations,
            structural_uses: owners.records.structural_uses,
            associated_generics: generics.associated_types,
            conversions: owners.deferred.conversions,
            synthetic_bindings: owners.collected.synthetic_bindings,
            generics: generics.params,
            implied_bounds: owners.implied_bounds.into_bounds(),
            template_borrows: owners.records.template_borrows,
            template_clauses: owners.records.template_clauses,
            pending_checks: PendingChecks {
                modes: owners.deferred.mode_checks,
                possibly_private_reads,
            },
            ownership: OwnershipFacts {
                field_copies: self.copies,
                ..OwnershipFacts::default()
            },
            literal_generics: generics.literals,
            unnameable_types: owners.records.unnameable_types,
            closure_types: owners.records.closure_types,
            type_texts: owners.records.type_texts,
            warnings: owners.reports.warnings,
            checking: owners.records.checking,
        }
    }
}
