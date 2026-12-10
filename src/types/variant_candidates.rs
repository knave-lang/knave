use super::expectation::Expectation;
use super::passing::PassingTables;
use super::problems::TypeProblems;
use super::short_pattern::ShortPattern;
use super::ty::Type;
use super::unification::Unification;
use super::unifier::Unifier;
use super::variant_names::VariantNames;
use super::variant_payloads::VariantPayloads;
use super::variant_site::VariantSite;
use super::variant_target::VariantTarget;
use crate::core::{BindingId, BindingKind, VariantInfo};
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) struct VariantCandidates<'a> {
    tables: PassingTables<'a>,
    unifier: &'a mut Unifier,
}

impl<'a> VariantCandidates<'a> {
    pub(super) fn new(tables: PassingTables<'a>, unifier: &'a mut Unifier) -> Self {
        Self { tables, unifier }
    }

    pub(super) fn variant_site(
        &mut self,
        binding: BindingId,
        expected: Option<&Type>,
    ) -> VariantSite {
        let info = self.variant_info(binding);
        let type_arguments = match expected.map(|expected| self.unifier.shallow(expected)) {
            Some(Type::Named(expected_owner, arguments)) if expected_owner == info.owner => {
                arguments
            }
            _ => self.fresh_arguments(info.owner),
        };
        let shape = self.tables.declarations.types().enums.variant_shape(info);
        let stored = shape.storage(&type_arguments, self.unifier);
        let payload = VariantPayloads::new(self.tables.declarations.types())
            .seen_by_patterns(info.owner, info.index, stored);
        VariantSite {
            info,
            type_arguments,
            payload,
        }
    }

    pub(super) fn short_pattern_target(
        &mut self,
        short: &ShortPattern<'_>,
        matched: &Type,
    ) -> Result<VariantTarget, Diagnostic> {
        if let Type::Named(owner, arguments) = self.unifier.shallow(matched) {
            let named = short
                .candidates
                .iter()
                .find(|candidate| self.variant_info(**candidate).owner == owner);
            if let Some(&binding) = named {
                return Ok(VariantTarget::new(
                    binding,
                    self.variant_info(binding),
                    arguments,
                ));
            }
            if let Some(target) = self.declared_short_target(short, owner, arguments) {
                return target;
            }
        }
        let binding = if matches!(self.unifier.shallow(matched), Type::Var(_)) {
            self.unique_candidate(short.candidates, short.span)?
        } else {
            self.candidates_by_owner(short.candidates)[0]
        };
        let info = self.variant_info(binding);
        let arguments = self.fresh_arguments(info.owner);
        let expected = Type::Named(info.owner, arguments.clone());
        self.unification()
            .expect(Expectation::plain(&expected), matched, short.span)?;
        Ok(VariantTarget::new(binding, info, arguments))
    }

    fn declared_short_target(
        &self,
        short: &ShortPattern<'_>,
        owner: BindingId,
        arguments: Vec<Type>,
    ) -> Option<Result<VariantTarget, Diagnostic>> {
        let definition = self.tables.declarations.types().enums.get(owner)?;
        let enum_name = self.tables.bindings.get(owner).name();
        let index = VariantNames::of(definition).index_of(short.name, enum_name, short.span);
        Some(index.map(|index| {
            let binding = self.candidate_binding(short.candidates, owner, index);
            let info = VariantInfo {
                owner,
                index,
                arity: definition.variants[index].arity(),
            };
            VariantTarget::new(binding, info, arguments)
        }))
    }

    fn candidates_by_owner(&self, candidates: &[BindingId]) -> Vec<BindingId> {
        let mut by_owner = candidates.to_vec();
        by_owner.sort_by_key(|candidate| self.variant_info(*candidate).owner);
        by_owner.dedup_by_key(|candidate| self.variant_info(*candidate).owner);
        by_owner
    }

    pub(super) fn unique_candidate(
        &self,
        candidates: &[BindingId],
        span: Span,
    ) -> Result<BindingId, Diagnostic> {
        let by_owner = self.candidates_by_owner(candidates);
        match by_owner.as_slice() {
            [candidate] => Ok(*candidate),
            _ => {
                let names: Vec<String> = by_owner
                    .iter()
                    .map(|candidate| self.variant_info(*candidate).owner)
                    .map(|owner| self.tables.bindings.get(owner).name().to_string())
                    .collect();
                Err(TypeProblems::ambiguous_variant("", &names, span))
            }
        }
    }

    fn candidate_binding(
        &self,
        candidates: &[BindingId],
        owner: BindingId,
        index: usize,
    ) -> BindingId {
        *candidates
            .iter()
            .find(|binding| {
                matches!(
                    self.tables.bindings.get(**binding).kind(),
                    BindingKind::Variant(_, info) if info.owner == owner && info.index == index
                )
            })
            .unwrap_or(&candidates[0])
    }

    pub(super) fn variant_info(&self, binding: BindingId) -> VariantInfo {
        match self.tables.bindings.get(binding).kind() {
            BindingKind::Variant(_, info) => info,
            _ => unreachable!("a variant pattern names a variant binding"),
        }
    }

    pub(super) fn variant_name(&self, binding: BindingId) -> &'a str {
        self.tables
            .bindings
            .get(binding)
            .name()
            .rsplit('/')
            .next()
            .unwrap_or_default()
    }

    pub(super) fn fresh_arguments(&mut self, owner: BindingId) -> Vec<Type> {
        let count = self.tables.collected.type_arity(owner);
        (0..count).map(|_| self.unifier.fresh()).collect()
    }

    fn unification(&mut self) -> Unification<'_> {
        self.tables.unification(self.unifier)
    }
}
