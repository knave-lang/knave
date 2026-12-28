use super::display::NameDisplay;
use super::expectation::Expectation;
use super::passing::PassingTables;
use super::problems::CaseProblems;
use super::short_pattern::ShortPattern;
use super::ty::Type;
use super::unification::Unification;
use super::unifier::Unifier;
use super::variant_names::VariantNames;
use super::variant_payloads::VariantPayloads;
use super::variant_site::VariantSite;
use super::variant_target::VariantTarget;
use super::written_parameters::WrittenExtent;
use super::written_parameters::WrittenParts;
use crate::core::{BindingId, BindingKind, QualifiedName, VariantInfo};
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
        hint: Option<&Expectation>,
    ) -> VariantSite {
        let info = self.variant_info(binding);
        let expected = hint.map(|hint| (self.unifier.shallow(hint.expected), hint.written_parts()));
        let (type_arguments, written) = match expected {
            Some((Type::Named(expected_owner, arguments), written))
                if expected_owner == info.owner =>
            {
                (arguments, self.written_payload(info, written))
            }
            _ => (self.fresh_arguments(info.owner), WrittenParts::all_whole()),
        };
        let shape = self.tables.declarations.types().enums.variant_shape(info);
        let stored = shape.storage(&type_arguments, self.unifier);
        let payload = VariantPayloads::new(self.tables.declarations.types())
            .seen_by_patterns(info.owner, info.index, stored);
        VariantSite {
            info,
            type_arguments,
            payload,
            written,
        }
    }

    fn written_payload(&self, info: VariantInfo, arguments: WrittenExtent) -> WrittenParts {
        if arguments == WrittenExtent::Whole {
            return WrittenParts::all_whole();
        }
        let definition = self.tables.declarations.types().enums.get(info.owner);
        let declared = definition.map_or_else(Vec::new, |definition| {
            definition.variants[info.index].payload_types()
        });
        WrittenParts::of_declared(&declared)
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
        let names = VariantNames::of(definition);
        let index = (names.index_of(short.name))
            .ok_or_else(|| names.unknown(short.name, &self.shown_name(owner), short.span));
        Some(index.map(|index| {
            let binding = short.candidates[0];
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
                    .map(|owner| self.shown_name(owner))
                    .collect();
                Err(CaseProblems::ambiguous(&names, span))
            }
        }
    }

    fn shown_name(&self, owner: BindingId) -> String {
        NameDisplay::new(self.tables.bindings).show(owner)
    }

    pub(super) fn variant_info(&self, binding: BindingId) -> VariantInfo {
        match self.tables.bindings.get(binding).kind() {
            BindingKind::Variant(_, info) => info,
            _ => unreachable!("a variant pattern names a variant binding"),
        }
    }

    pub(super) fn variant_name(&self, binding: BindingId) -> &'a str {
        let name = self.tables.bindings.get(binding).name();
        QualifiedName::new(name).last_segment().unwrap_or(name)
    }

    fn fresh_arguments(&mut self, owner: BindingId) -> Vec<Type> {
        (self.tables.collected.type_arities).fresh_arguments(owner, self.unifier)
    }

    fn unification(&mut self) -> Unification<'_> {
        self.tables.unification(self.unifier)
    }
}

#[cfg(test)]
mod tests {
    use super::super::passing::PassingFixture;
    use super::super::short_pattern::ShortPattern;
    use super::super::ty::Type;
    use crate::core::{BindingId, PatternArguments, VariantInfo};
    use crate::diagnostic::FinishedMessage;
    use crate::types::expectation::Expectation;

    struct VariantCandidatesFixture {
        passing: PassingFixture,
    }

    impl VariantCandidatesFixture {
        const SOURCE: &'static str = "
            (defenum light red green)
            (defenum paint blue red)
            (defenum shade dark (red i64))";

        fn new() -> Self {
            Self {
                passing: PassingFixture::of_source(Self::SOURCE),
            }
        }

        fn case(&self, name: &str) -> BindingId {
            self.passing.binding(name)
        }

        fn unique_candidate(&mut self, names: &[&str]) -> Result<BindingId, Vec<String>> {
            let candidates: Vec<BindingId> = names.iter().map(|name| self.case(name)).collect();
            self.passing
                .variant_candidates()
                .unique_candidate(&candidates, PassingFixture::span())
                .map_err(|problem| FinishedMessage::of(&problem).diagnostic().notes().to_vec())
        }

        fn short_pattern_target(
            &mut self,
            name: &str,
            candidates: &[&str],
            matched: &str,
        ) -> (BindingId, VariantInfo) {
            let candidates: Vec<BindingId> =
                candidates.iter().map(|name| self.case(name)).collect();
            let matched = Type::Named(self.case(matched), Vec::new());
            let written = PatternArguments::default();
            let short = ShortPattern {
                name,
                candidates: &candidates,
                written: &written,
                span: PassingFixture::span(),
            };
            let target = self
                .passing
                .variant_candidates()
                .short_pattern_target(&short, &matched)
                .unwrap_or_else(|_| panic!("the matched enum declares the case"));
            (target.binding, target.info)
        }
    }

    #[test]
    fn a_case_listed_twice_is_one_candidate() {
        let mut fixture = VariantCandidatesFixture::new();
        let unique = fixture.unique_candidate(&["light/red", "light/red"]);
        assert_eq!(unique, Ok(fixture.case("light/red")));
    }

    #[test]
    fn an_ambiguous_case_names_each_enum_once() {
        let mut fixture = VariantCandidatesFixture::new();
        let notes = fixture.unique_candidate(&["light/red", "paint/red", "light/green"]);
        assert_eq!(
            notes,
            Err(vec!["this case name fits `light` and `paint`".to_string()])
        );
    }

    #[test]
    fn a_case_of_an_enum_with_no_candidate_takes_the_first_candidate() {
        let mut fixture = VariantCandidatesFixture::new();
        let (binding, _) =
            fixture.short_pattern_target("red", &["light/red", "paint/red"], "shade");
        assert_eq!(binding, fixture.case("light/red"));
    }

    #[test]
    fn a_case_of_an_enum_with_no_candidate_takes_the_case_of_the_matched_enum() {
        let mut fixture = VariantCandidatesFixture::new();
        let (_, info) = fixture.short_pattern_target("red", &["light/red", "paint/red"], "shade");
        let shade = fixture.case("shade");
        assert_eq!(
            info,
            VariantInfo {
                owner: shade,
                index: 1,
                arity: 1
            }
        );
    }

    #[test]
    fn an_expected_type_of_another_enum_gives_a_case_no_type_arguments() {
        let mut fixture = VariantCandidatesFixture::new();
        let red = fixture.case("light/red");
        let expected = Type::Named(fixture.case("paint"), vec![Type::bool()]);
        let site = (fixture.passing.variant_candidates())
            .variant_site(red, Some(&Expectation::plain(&expected)));
        assert!(site.type_arguments.is_empty());
    }
}
