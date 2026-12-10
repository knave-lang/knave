use rustc_hash::FxHashSet;

use crate::core::{BindingId, Expr};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::Program;
use crate::source::Span;
use crate::types::check_round::{CheckRound, RoundGrowth};
use crate::types::checker::TypeChecker;
use crate::types::collection::Collection;
use crate::types::expectation::Expectation;
use crate::types::forms::{OpenUnknowns, PlaceWrites};
use crate::types::graph::DefinitionGraph;
use crate::types::open_set_at::OpenSetAt;
use crate::types::pinning::InstantiationReport;
use crate::types::problems::{MismatchContext, TypeProblems};
use crate::types::synthetic_call::SyntheticCall;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::typed::AssignmentPath;
use crate::types::{GenericId, Type, TypedExpr, TypedProgram};

pub(in crate::types) struct OpenCollections {
    generics: Vec<(GenericId, Span)>,
}

impl OpenCollections {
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
            if !report.is_used(owner) || Self::is_pinned(&report, owner, *generic) {
                continue;
            }
            if Self::passes_only_sequences(&report, typed, owner, *generic) {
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

    fn passes_only_sequences(
        report: &InstantiationReport,
        typed: &TypedProgram,
        owner: BindingId,
        generic: GenericId,
    ) -> bool {
        SequenceUses::new(report, typed).reach_only_sequences(owner, generic)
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
            .all(|(_, used)| used.as_ref().is_some_and(|ty| self.is_sequence(ty)))
    }

    fn is_sequence(&mut self, ty: &Type) -> bool {
        match ty.referent() {
            Type::Generic(caller_generic) => OpenCollections::owner(self.typed, *caller_generic)
                .is_some_and(|caller| self.reach_only_sequences(caller, *caller_generic)),
            passed => Collection::of_referent(passed, self.typed.declarations.types().rust_types())
                .is_some_and(|collection| collection.key_conversion().is_some()),
        }
    }
}

impl TypeChecker {
    pub(super) fn infer_open_set_at(
        &mut self,
        value: TypedExpr,
        keys: &[Expr],
        item: &Expr,
        span: Span,
    ) -> Result<TypedExpr, Diagnostic> {
        let open = OpenSetAt {
            collection: value.ty.clone(),
            key: self.inference.unifier.fresh(),
            item: self.inference.unifier.fresh(),
            span: value.span,
        };
        let parameters = vec![
            Type::mutable(open.collection.clone()),
            open.key.clone(),
            open.item.clone(),
        ];
        let mut arguments = keys.to_vec();
        arguments.push(item.clone());
        self.deferred.open_set_ats.push(open);
        let template = SyntheticTemplate::set_at(1);
        let call = SyntheticCall {
            signature: SyntheticSignature {
                template: &template,
                parameters,
                result: Type::unit(),
            },
            value,
            arguments: &arguments,
            span,
        };
        self.type_place_write(call, AssignmentPath::Elements)
    }

    pub(super) fn is_open_collection(&self, value: &TypedExpr, depth: usize) -> bool {
        const ONE_KEY: usize = 1;
        depth == ONE_KEY
            && !self.vector_bases.contains(&value.span)
            && !self.inference.defaults_literal_parameters()
            && OpenUnknowns::is_open(self, &self.inference.unifier.resolve(&value.ty))
    }

    pub(in crate::types) fn close_open_set_ats(&mut self) {
        for open in std::mem::take(&mut self.deferred.open_set_ats) {
            if let Err(diagnostic) = self.close_open_set_at(&open) {
                self.diagnostics.push(diagnostic);
            }
        }
    }

    pub(in crate::types) fn open_collections(&mut self) -> OpenCollections {
        let generics = std::mem::take(&mut self.deferred.unsettled_collections)
            .into_iter()
            .filter_map(
                |(collection, span)| match self.inference.unifier.resolve(&collection) {
                    Type::Generic(generic) => Some((generic, span)),
                    _ => None,
                },
            )
            .collect();
        OpenCollections { generics }
    }

    fn close_open_set_at(&mut self, open: &OpenSetAt) -> Result<(), Diagnostic> {
        let resolved = self.inference.unifier.resolve(&open.collection);
        if matches!(resolved, Type::Var(_)) {
            self.deferred
                .unsettled_collections
                .push((open.collection.clone(), open.span));
            return Ok(());
        }
        let collection = Collection::of_referent(&resolved, &self.declarations.types().rust_types)
            .filter(|collection| !collection.is_map())
            .ok_or_else(|| {
                TypeProblems::mismatch(
                    "a vector",
                    &self.display().show(&resolved),
                    open.span,
                    MismatchContext::Plain,
                )
            })?;
        let target = self.prelude_types().slice_of(open.item.clone());
        self.unification()
            .expect(Expectation::plain(&target), collection.ty(), open.span)?;
        self.unification()
            .expect(Expectation::plain(&Collection::INDEX), &open.key, open.span)
    }
}
