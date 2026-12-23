use rustc_hash::{FxHashMap, FxHashSet};

use super::literal_bounds::LiteralBounds;
use super::literal_uses::LiteralUses;
use super::one_type_choice::OneTypeChoice;
use super::open_body::OpenBody;
use super::pasted_literals::PastedLiterals;
use super::pinned_signature::PinnedSignature;
use super::shown_program::ShownProgram;
use super::signature_search::SignatureSearch;
use super::suggested_scheme::SuggestedScheme;
use crate::types::admissible_types::AdmissibleTypes;
use crate::types::open_literals::LiteralKind;
use crate::types::open_literals::OpenScheme;
use crate::types::pasted_type::PastedType;
use crate::types::ty::{GenericId, Type};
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
        (self.search())
            .best_keeping(&FxHashSet::default())
            .into_text()
    }

    pub(in crate::types) fn with_type_parameter(&self, disputed: GenericId) -> Option<PastedType> {
        let kept: FxHashSet<GenericId> = (self.definition.scheme.params.iter())
            .map(|param| param.id)
            .filter(|generic| self.may_stay_generic(*generic) && self.body_accepts(*generic))
            .collect();
        if !kept.contains(&disputed) {
            return None;
        }
        let only_disputed = FxHashSet::from_iter([disputed]);
        [kept, only_disputed]
            .iter()
            .find_map(|kept| self.search().fault_free_keeping(kept))
            .map(SuggestedScheme::into_text)
    }

    fn search(&self) -> SignatureSearch<'u, 'a> {
        SignatureSearch::new(
            self.pinned_signature(),
            self.one_type_choice(),
            self.program.judge,
        )
    }

    pub(in crate::types) fn open_scheme(&self) -> Option<OpenScheme> {
        let disputed = self.literals(|id| self.uses.disagree(id));
        if disputed.is_empty() {
            return None;
        }
        let defaults = (self.literals(|id| !self.uses.disagree(id)).into_iter())
            .map(|(id, literal)| (id, Type::Primitive(literal.default_type())))
            .collect();
        Some(OpenScheme::inferred(
            self.pinned_signature().scheme_with(&defaults),
            disputed,
        ))
    }

    fn literals(&self, includes: impl Fn(GenericId) -> bool) -> FxHashMap<GenericId, LiteralKind> {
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
            .preferred_types(|generic| generic != literal);
        let scheme = self.pinned_signature().bounded_scheme(&decided);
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

    fn one_type_choice(&self) -> OneTypeChoice<'u, 'a> {
        OneTypeChoice::new(self.definition, self.uses, self.program)
    }

    fn pinned_signature(&self) -> PinnedSignature<'a> {
        PinnedSignature::new(self.definition, self.program)
    }

    fn literal_bounds(&self) -> LiteralBounds<'a> {
        LiteralBounds::new(self.program.latest)
    }
}
