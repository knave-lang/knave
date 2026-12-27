use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::Program;
use crate::source::Span;
use crate::types::check_round::{CheckRound, RoundGrowth};
use crate::types::collection::Collection;
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::expectation::Expectation;
use crate::types::function_uses::FunctionUses;
use crate::types::graph::DefinitionGraph;
use crate::types::open_write::OpenWrite;
use crate::types::passing::PassingTables;
use crate::types::pinning::InstantiationReport;
use crate::types::prelude_types::PreludeTypes;
use crate::types::problems::{MismatchContext, TypeProblems};
use crate::types::unification::Unification;
use crate::types::unifier::Unifier;
use crate::types::{GenericId, Type, TypedProgram};

pub(in crate::types) struct OpenCollections<'a> {
    tables: PassingTables<'a>,
    unifier: &'a mut Unifier,
    deferred: &'a mut DeferredDecisions,
}

impl<'a> OpenCollections<'a> {
    pub(in crate::types) fn new(
        tables: PassingTables<'a>,
        unifier: &'a mut Unifier,
        deferred: &'a mut DeferredDecisions,
    ) -> Self {
        Self {
            tables,
            unifier,
            deferred,
        }
    }

    pub(in crate::types) fn close(&mut self) -> Diagnostics {
        let mut diagnostics = Diagnostics::default();
        for open in std::mem::take(&mut self.deferred.open_writes) {
            if let Err(diagnostic) = self.close_write(&open) {
                diagnostics.push(diagnostic);
            }
        }
        diagnostics
    }

    pub(in crate::types) fn unsettled(self) -> UnsettledCollections {
        let generics = std::mem::take(&mut self.deferred.unsettled_collections)
            .into_iter()
            .filter_map(
                |(collection, span)| match self.unifier.resolve(&collection) {
                    Type::Generic(generic) => Some((generic, span)),
                    _ => None,
                },
            )
            .collect();
        UnsettledCollections { generics }
    }

    fn close_write(&mut self, open: &OpenWrite) -> Result<(), Diagnostic> {
        let resolved = self.unifier.resolve(&open.collection);
        if matches!(resolved, Type::Var(_)) {
            self.deferred
                .unsettled_collections
                .push((open.collection.clone(), open.span));
            return Ok(());
        }
        let collection = self.vector(&resolved, open.span)?;
        let rust_types = self.tables.declarations.types().rust_types();
        let target = PreludeTypes::new(rust_types).slice_of(open.item.clone());
        self.unification()
            .expect(Expectation::plain(&target), collection.ty(), open.span)?;
        self.unification()
            .expect(Expectation::plain(&Collection::INDEX), &open.key, open.span)
    }

    fn vector(&self, resolved: &Type, span: Span) -> Result<Collection, Diagnostic> {
        Collection::of_referent(resolved, self.tables.declarations.types().rust_types())
            .filter(|collection| !collection.is_map())
            .ok_or_else(|| {
                TypeProblems::mismatch(
                    "a vector",
                    &self.tables.display().show(resolved),
                    span,
                    MismatchContext::Plain,
                )
            })
    }

    fn unification(&mut self) -> Unification<'_> {
        self.tables.unification(self.unifier)
    }
}

#[derive(Default)]
pub(in crate::types) struct UnsettledCollections {
    generics: Vec<(GenericId, Span)>,
}

impl UnsettledCollections {
    pub(in crate::types) fn round(
        &self,
        typed: Result<TypedProgram, Diagnostics>,
        program: &Program,
        graph: &DefinitionGraph,
    ) -> CheckRound {
        let found = typed.and_then(|typed| Ok((self.vector_bases(program, graph, &typed)?, typed)));
        match found {
            Ok((found, typed)) if found.is_empty() => CheckRound::Checked(Box::new(typed)),
            Ok((found, typed)) => {
                CheckRound::Grown(RoundGrowth::VectorBases(found), typed.checking)
            }
            Err(diagnostics) => CheckRound::Failed(diagnostics),
        }
    }

    pub(in crate::types) fn vector_bases(
        &self,
        program: &Program,
        graph: &DefinitionGraph,
        typed: &TypedProgram,
    ) -> Result<FxHashSet<Span>, Diagnostics> {
        let mut vector_bases = FxHashSet::default();
        if self.generics.is_empty() {
            return Ok(vector_bases);
        }
        let report = InstantiationReport::of(program, graph, typed);
        let mut diagnostics = Diagnostics::default();
        for (generic, span) in &self.generics {
            let Some(owner) = Self::owner(typed, *generic) else {
                continue;
            };
            if Self::is_unused(&report, owner) || Self::is_pinned(&report, owner, *generic) {
                continue;
            }
            if SequenceUses::new(&report, typed).reach_only_sequences(owner, *generic) {
                vector_bases.insert(*span);
            } else {
                diagnostics.push(TypeProblems::unknown_collection(*span));
            }
        }
        if diagnostics.has_errors() {
            return Err(diagnostics);
        }
        Ok(vector_bases)
    }

    fn owner(typed: &TypedProgram, generic: GenericId) -> Option<BindingId> {
        typed
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .find(|definition| {
                definition
                    .scheme
                    .params
                    .iter()
                    .any(|param| param.id == generic)
            })
            .map(|definition| definition.binding)
    }

    fn is_unused(report: &InstantiationReport, owner: BindingId) -> bool {
        (report.uses_of(owner)).is_none_or(FunctionUses::is_unused)
    }

    fn is_pinned(report: &InstantiationReport, owner: BindingId, generic: GenericId) -> bool {
        report
            .one_type(owner)
            .is_some_and(|pinned| pinned.contains_key(&generic))
    }
}

struct SequenceUses<'a> {
    report: &'a InstantiationReport,
    typed: &'a TypedProgram,
    visited: FxHashSet<GenericId>,
}

impl<'a> SequenceUses<'a> {
    fn new(report: &'a InstantiationReport, typed: &'a TypedProgram) -> Self {
        Self {
            report,
            typed,
            visited: FxHashSet::default(),
        }
    }

    fn reach_only_sequences(&mut self, owner: BindingId, generic: GenericId) -> bool {
        if !self.visited.insert(generic) {
            return true;
        }
        self.report
            .sited_uses_of(owner, generic)
            .iter()
            .all(|used| (used.passed.as_ref()).is_some_and(|ty| self.is_sequence(ty)))
    }

    fn is_sequence(&mut self, ty: &Type) -> bool {
        match ty.referent() {
            Type::Generic(caller_generic) => {
                UnsettledCollections::owner(self.typed, *caller_generic)
                    .is_some_and(|caller| self.reach_only_sequences(caller, *caller_generic))
            }
            passed => Collection::of_referent(passed, self.typed.declarations.types().rust_types())
                .is_some_and(|collection| collection.key_conversion().is_some()),
        }
    }
}
