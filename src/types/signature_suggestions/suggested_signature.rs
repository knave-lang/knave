use rustc_hash::{FxHashMap, FxHashSet};

use super::literal_bounds::LiteralBounds;
use super::literal_uses::LiteralUses;
use super::one_type_choice::OneTypeChoice;
use super::open_body::OpenBody;
use super::pasted_literals::PastedLiterals;
use super::shown_program::ShownProgram;
use super::suggested_scheme::SuggestedScheme;
use crate::types::admissible_types::AdmissibleTypes;
use crate::types::open_literals::LiteralKind;
use crate::types::open_literals::OpenScheme;
use crate::types::pasted_type::PastedType;
use crate::types::ty::{GenericId, GenericParam, Scheme, Type};
use crate::types::type_paster::TypePaster;
use crate::types::typed::TypedDefinition;

pub(in crate::types) struct SuggestedSignature<'u, 'a> {
    definition: &'a TypedDefinition,
    uses: &'u LiteralUses<'a>,
    program: ShownProgram<'a>,
}

impl<'u, 'a> SuggestedSignature<'u, 'a> {
    pub(in crate::types) fn new(
        definition: &'a TypedDefinition,
        uses: &'u LiteralUses<'a>,
        program: ShownProgram<'a>,
    ) -> Self {
        Self {
            definition,
            uses,
            program,
        }
    }

    pub(in crate::types) fn with_one_type(&self) -> PastedType {
        let every_literal = self.one_type_choice().one_types(|_| true);
        self.pasted(&self.scheme_with(&every_literal))
    }

    pub(in crate::types) fn with_type_parameters(
        &self,
        disputed: GenericId,
    ) -> Vec<SuggestedScheme> {
        let kept: FxHashSet<GenericId> = (self.definition.scheme.params.iter())
            .map(|param| param.id)
            .filter(|generic| self.may_stay_generic(*generic) && self.body_accepts(*generic))
            .collect();
        if !kept.contains(&disputed) {
            return Vec::new();
        }
        let widest = self.keeping(&kept);
        let narrower = (kept.len() > 1).then(|| self.keeping(&FxHashSet::from_iter([disputed])));
        std::iter::once(widest).chain(narrower).collect()
    }

    pub(in crate::types) fn open_scheme(&self) -> Option<OpenScheme> {
        let disputed = self.literals(|id| self.uses.disagree(id));
        if disputed.is_empty() {
            return None;
        }
        let defaults = (self.literals(|id| !self.uses.disagree(id)).into_iter())
            .map(|(id, literal)| (id, Type::Primitive(literal.default_type())))
            .collect();
        Some(OpenScheme::inferred(self.scheme_with(&defaults), disputed))
    }

    fn keeping(&self, kept: &FxHashSet<GenericId>) -> SuggestedScheme {
        let one_types = (self.one_type_choice()).one_types(|generic| !kept.contains(&generic));
        let left_open =
            self.literals(|id| one_types.contains_key(&id) && self.a_parameter_mentions(id));
        self.giving(one_types, left_open)
    }

    pub(super) fn giving(
        &self,
        mut one_types: FxHashMap<GenericId, Type>,
        left_open: FxHashMap<GenericId, LiteralKind>,
    ) -> SuggestedScheme {
        let suggested = self.suggested(self.bounded_scheme(&one_types));
        if left_open.is_empty() {
            return suggested;
        }
        one_types.retain(|generic, _| !left_open.contains_key(generic));
        let for_callers = self.bounded_scheme(&one_types);
        suggested.open_to_callers(OpenScheme::written(for_callers, left_open))
    }

    fn bounded_scheme(&self, one_types: &FxHashMap<GenericId, Type>) -> Scheme {
        self.literal_bounds().added_to(self.scheme_with(one_types))
    }

    pub(super) fn literals(
        &self,
        includes: impl Fn(GenericId) -> bool,
    ) -> FxHashMap<GenericId, LiteralKind> {
        (self.definition.scheme.params.iter())
            .filter(|param| includes(param.id))
            .filter_map(|param| Some((param.id, self.program.latest.literal_kind(param.id)?)))
            .collect()
    }

    fn may_stay_generic(&self, generic: GenericId) -> bool {
        self.needs_type_parameter(generic) && self.every_open_use_fits(generic)
    }

    fn needs_type_parameter(&self, generic: GenericId) -> bool {
        self.a_parameter_mentions(generic) || self.uses.disagree(generic)
    }

    fn body_accepts(&self, literal: GenericId) -> bool {
        let decided = self
            .one_type_choice()
            .one_types(|generic| generic != literal);
        let scheme = self.literal_bounds().added_to(self.scheme_with(&decided));
        let generics = (scheme.params.iter())
            .map(|param| (param.id, param.clone()))
            .collect();
        let latest = self.program.latest;
        let traits = latest.typed().declarations.traits().table();
        OpenBody::new(self.definition, latest, &decided)
            .accepts(&AdmissibleTypes::new(&generics, traits))
    }

    pub(in crate::types) fn a_parameter_mentions(&self, generic: GenericId) -> bool {
        (self.parameters().iter()).any(|parameter| parameter.mentions(generic))
    }

    fn parameters(&self) -> &'a [Type] {
        match &self.definition.scheme.body {
            Type::Function(_, parameters, _) => parameters,
            _ => &[],
        }
    }

    fn every_open_use_fits(&self, generic: GenericId) -> bool {
        let given_one_type = self.given_one_type();
        let bounds = self.literal_bounds();
        (self.program.unpinned.literal_for(generic, self.definition)).is_some_and(|literal| {
            PastedLiterals::of(self.definition.binding, self.program).every_open_use_takes(
                literal,
                &given_one_type,
                |default| bounds.accept(generic, default),
            )
        })
    }

    fn given_one_type(&self) -> FxHashSet<GenericId> {
        (self.definition.scheme.params.iter())
            .map(|param| param.id)
            .filter(|generic| !self.needs_type_parameter(*generic))
            .filter_map(|generic| self.program.unpinned.literal_for(generic, self.definition))
            .collect()
    }

    fn scheme_with(&self, one_types: &FxHashMap<GenericId, Type>) -> Scheme {
        let scheme = &self.definition.scheme;
        let params = (scheme.params.iter())
            .filter(|param| !one_types.contains_key(&param.id))
            .map(|param| GenericParam {
                bounds: (param.bounds.iter())
                    .map(|bound| bound.substituted(one_types))
                    .collect(),
                ..param.clone()
            })
            .collect();
        Scheme {
            lifetimes: scheme.lifetimes.clone(),
            params,
            body: scheme.body.substitute(one_types),
        }
    }

    fn one_type_choice(&self) -> OneTypeChoice<'u, 'a> {
        OneTypeChoice::new(self.definition, self.uses, self.program)
    }

    fn literal_bounds(&self) -> LiteralBounds<'a> {
        LiteralBounds::new(self.program.latest)
    }

    fn suggested(&self, scheme: Scheme) -> SuggestedScheme {
        let traits = self.program.latest.typed().declarations.traits();
        let fields = traits.rust_paths().field_traits().bindings();
        let text = self.pasted(&scheme);
        SuggestedScheme::new(scheme, text, fields)
    }

    fn pasted(&self, scheme: &Scheme) -> PastedType {
        TypePaster::paste_scheme(self.program.display, scheme)
    }
}
