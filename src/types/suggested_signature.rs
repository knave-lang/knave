use rustc_hash::FxHashMap;

use super::admissible_types::AdmissibleTypes;
use super::literal_hold::LiteralHold;
use super::literal_uses::LiteralUses;
use super::open_body::OpenBody;
use super::pasted_type::PastedType;
use super::shown_program::ShownProgram;
use super::ty::{Bound, GenericId, GenericParam, Scheme, Type};
use super::type_paster::TypePaster;
use super::typed::TypedDefinition;
use crate::core::PrimitiveType;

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

    pub(super) fn with_type_parameters(&self) -> Option<PastedType> {
        let by_argument = |generic| self.is_decided_by_an_argument(generic);
        self.keeping(|generic| by_argument(generic) || self.is_disputed_and_decided(generic))
            .or_else(|| self.keeping(by_argument))
    }

    fn keeping(&self, keeps_type_parameter: impl Fn(GenericId) -> bool) -> Option<PastedType> {
        let decided = self.one_types(|generic| !keeps_type_parameter(generic));
        let scheme = self.with_literal_bounds(self.scheme_with(&decided));
        let generics = (scheme.params.iter())
            .map(|param| (param.id, param.clone()))
            .collect();
        let latest = self.program.latest;
        let traits = latest.typed().declarations.traits().table();
        OpenBody::new(self.definition, latest, &decided)
            .accepts(&AdmissibleTypes::new(&generics, traits))
            .then(|| self.pasted(&scheme))
    }

    pub(super) fn is_decided_by_an_argument(&self, generic: GenericId) -> bool {
        match &self.definition.scheme.body {
            Type::Function(_, parameters, _) => {
                (parameters.iter()).any(|parameter| parameter.mentions(generic))
            }
            _ => false,
        }
    }

    fn is_disputed_and_decided(&self, generic: GenericId) -> bool {
        self.uses.disagree(generic)
            && (self.hold_of(generic)).is_some_and(|hold| hold.every_use_decides())
    }

    fn one_types(&self, takes_one_type: impl Fn(GenericId) -> bool) -> FxHashMap<GenericId, Type> {
        (self.definition.scheme.params.iter())
            .filter(|param| takes_one_type(param.id))
            .filter_map(|param| Some((param.id, self.one_type(param.id)?)))
            .collect()
    }

    fn one_type(&self, generic: GenericId) -> Option<Type> {
        let literal = self
            .program
            .latest
            .typed()
            .literal_generics
            .kind_of(generic)?;
        let default = Type::Primitive(literal.default_type());
        if self.uses.concrete(generic).any(|used| *used == default) {
            return Some(default);
        }
        Some(self.fitting_use(generic).cloned().unwrap_or(default))
    }

    fn fitting_use(&self, generic: GenericId) -> Option<&'a Type> {
        let hold = self.hold_of(generic)?;
        (self.uses.concrete(generic)).find(|used| hold.fits(used))
    }

    fn hold_of(&self, generic: GenericId) -> Option<LiteralHold<'a>> {
        let unpinned = self.program.unpinned;
        let literal = unpinned.literal_for(generic, self.definition)?;
        Some(LiteralHold::of(
            literal,
            unpinned,
            self.program.unpinned_flow.get(),
        ))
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

    fn pasted(&self, scheme: &Scheme) -> PastedType {
        TypePaster::paste_scheme(self.program.display, scheme)
    }

    fn with_literal_bounds(&self, scheme: Scheme) -> Scheme {
        let params = (scheme.params.iter())
            .map(|param| self.with_literal_bound(param))
            .collect();
        Scheme { params, ..scheme }
    }

    fn with_literal_bound(&self, param: &GenericParam) -> GenericParam {
        let mut bounded = param.clone();
        let literal_bound = self.literal_bound(param.id).filter(|bound| {
            !param
                .bounds
                .iter()
                .any(|known| known.binding == bound.binding)
        });
        bounded.bounds.extend(literal_bound);
        bounded
    }

    fn literal_bound(&self, generic: GenericId) -> Option<Bound> {
        let literal = self
            .program
            .latest
            .typed()
            .literal_generics
            .kind_of(generic)?;
        let accepted: Vec<Type> = PrimitiveType::all()
            .filter(|primitive| literal.accepts(*primitive))
            .map(Type::Primitive)
            .collect();
        let traits = self.program.latest.typed().declarations.traits().table();
        traits.implemented_exactly_by(&accepted).map(Bound::plain)
    }
}
