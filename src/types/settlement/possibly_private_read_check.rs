use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::Program;
use crate::types::fields::{FieldReaders, FieldVisibility, PossiblyPrivateRead};
use crate::types::graph::DefinitionGraph;
use crate::types::pinning::InstantiationReport;
use crate::types::reaching_structs::ReachingStructs;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;

pub(in crate::types) struct PossiblyPrivateReadCheck<'p> {
    program: &'p Program,
    graph: &'p DefinitionGraph<'p>,
    typed: &'p TypedProgram,
}

impl<'p> PossiblyPrivateReadCheck<'p> {
    pub(in crate::types) fn new(
        program: &'p Program,
        graph: &'p DefinitionGraph<'p>,
        typed: &'p TypedProgram,
    ) -> Self {
        Self {
            program,
            graph,
            typed,
        }
    }

    pub(in crate::types) fn refusals(&self) -> Diagnostics {
        let possibly_private = &self.typed.pending_checks.possibly_private_reads;
        if possibly_private.is_empty() {
            return Diagnostics::default();
        }
        let report = InstantiationReport::of(self.program, self.graph, self.typed);
        let mut refused = FxHashSet::default();
        let refusals = (possibly_private.iter())
            .flat_map(|read| {
                self.owners(read, &report)
                    .into_iter()
                    .map(move |owner| (read, owner))
            })
            .filter_map(|(read, owner)| Some((read, owner, self.refusal(read, owner)?)))
            .filter(|(read, owner, _)| refused.insert((read.source(), *owner)))
            .map(|(_, _, refusal)| refusal);
        Diagnostics::from_iter(refusals)
    }

    fn refusal(&self, read: &PossiblyPrivateRead, owner: BindingId) -> Option<Diagnostic> {
        FieldVisibility::new(&self.typed.declarations, &self.typed.bindings)
            .refusal(owner, &[read.label()])
    }

    fn owners(
        &self,
        read: &PossiblyPrivateRead,
        report: &InstantiationReport,
    ) -> BTreeSet<BindingId> {
        match read.owner() {
            Type::Named(owner, _) => BTreeSet::from([*owner]),
            Type::Generic(generic) => self.reaching(*generic, report),
            _ => BTreeSet::new(),
        }
    }

    fn reaching(&self, generic: GenericId, report: &InstantiationReport) -> BTreeSet<BindingId> {
        (FieldReaders::of(self.typed).into_iter())
            .filter(|reader| reader.owner == generic)
            .flat_map(|reader| ReachingStructs::new(report).passed_to(reader.binding, generic))
            .map(|(owner, _)| owner)
            .collect()
    }
}
