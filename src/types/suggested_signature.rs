use rustc_hash::{FxHashMap, FxHashSet};

use super::admissible_types::AdmissibleTypes;
use super::literal_bounds::LiteralBounds;
use super::literal_hold::LiteralHold;
use super::literal_uses::LiteralUses;
use super::open_body::OpenBody;
use super::pasted_literals::PastedLiterals;
use super::pasted_type::PastedType;
use super::shown_program::ShownProgram;
use super::suggested_scheme::SuggestedScheme;
use super::ty::{GenericId, GenericParam, Scheme, Type};
use super::type_paster::TypePaster;
use super::typed::TypedDefinition;

pub(super) struct SuggestedSignature<'u, 'a> {
    definition: &'a TypedDefinition,
    uses: &'u LiteralUses<'a>,
    program: ShownProgram<'a>,
}

impl<'u, 'a> SuggestedSignature<'u, 'a> {
    pub(super) fn new(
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

    pub(super) fn with_one_type(&self) -> PastedType {
        let every_literal = self.one_types(|_| true);
        self.pasted(&self.scheme_with(&every_literal))
    }

    pub(super) fn with_type_parameter(&self, disputed: GenericId) -> Option<SuggestedScheme> {
        let kept: FxHashSet<GenericId> = (self.definition.scheme.params.iter())
            .map(|param| param.id)
            .filter(|generic| self.may_stay_generic(*generic) && self.body_accepts(*generic))
            .collect();
        kept.contains(&disputed).then(|| {
            let decided = self.one_types(|generic| !kept.contains(&generic));
            self.suggested(self.literal_bounds().added_to(self.scheme_with(&decided)))
        })
    }

    fn may_stay_generic(&self, generic: GenericId) -> bool {
        self.needs_type_parameter(generic) && self.every_open_use_fits(generic)
    }

    fn needs_type_parameter(&self, generic: GenericId) -> bool {
        self.a_parameter_mentions(generic) || self.uses.disagree(generic)
    }

    fn body_accepts(&self, literal: GenericId) -> bool {
        let decided = self.one_types(|generic| generic != literal);
        let scheme = self.literal_bounds().added_to(self.scheme_with(&decided));
        let generics = (scheme.params.iter())
            .map(|param| (param.id, param.clone()))
            .collect();
        let latest = self.program.latest;
        let traits = latest.typed().declarations.traits().table();
        OpenBody::new(self.definition, latest, &decided)
            .accepts(&AdmissibleTypes::new(&generics, traits))
    }

    pub(super) fn a_parameter_mentions(&self, generic: GenericId) -> bool {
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
        (self.unpinned_literal(generic)).is_some_and(|literal| {
            (self.pasted_literals()).every_open_use_takes(literal, &given_one_type, |default| {
                bounds.accept(generic, default)
            })
        })
    }

    fn given_one_type(&self) -> FxHashSet<GenericId> {
        (self.definition.scheme.params.iter())
            .map(|param| param.id)
            .filter(|generic| !self.needs_type_parameter(*generic))
            .filter_map(|generic| self.unpinned_literal(generic))
            .collect()
    }

    fn a_use_passes(&self, generic: GenericId, default: &Type) -> bool {
        self.uses.concrete(generic).any(|used| used == default)
            && (self.unpinned_literal(generic))
                .is_none_or(|literal| self.pasted_literals().a_use_passes(literal, default))
    }

    fn pasted_literals(&self) -> PastedLiterals<'a> {
        PastedLiterals::of(
            self.definition.binding,
            self.program.unpinned,
            self.program.unpinned_flow.get(),
        )
    }

    fn unpinned_literal(&self, generic: GenericId) -> Option<GenericId> {
        (self.program.unpinned).literal_for(generic, self.definition)
    }

    fn one_types(&self, takes_one_type: impl Fn(GenericId) -> bool) -> FxHashMap<GenericId, Type> {
        (self.definition.scheme.params.iter())
            .filter(|param| takes_one_type(param.id))
            .filter_map(|param| Some((param.id, self.one_type(param.id)?)))
            .collect()
    }

    fn one_type(&self, generic: GenericId) -> Option<Type> {
        let literal = self.program.latest.literal_kind(generic)?;
        let default = Type::Primitive(literal.default_type());
        if self.a_use_passes(generic, &default) {
            return Some(default);
        }
        let fitting = self.fitting_use(generic, &default);
        Some(fitting.cloned().unwrap_or(default))
    }

    fn fitting_use(&self, generic: GenericId, default: &Type) -> Option<&'a Type> {
        let literal = self.unpinned_literal(generic)?;
        let flow = self.program.unpinned_flow.get();
        let hold = LiteralHold::of(literal, self.program.unpinned, flow);
        (self.uses.concrete(generic)).find(|used| *used != default && hold.fits(used))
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
