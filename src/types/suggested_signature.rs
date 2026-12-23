use rustc_hash::FxHashMap;

use super::admissible::Admissible;
use super::admissible_types::AdmissibleTypes;
use super::literal_fit::LiteralFit;
use super::literal_hold::LiteralHold;
use super::literal_uses::LiteralUses;
use super::open_numbers::OpenNumbers;
use super::pasted_type::PastedType;
use super::shown_program::ShownProgram;
use super::ty::{Bound, GenericId, GenericParam, Scheme, Type};
use super::type_paster::TypePaster;
use super::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::{BindingId, PrimitiveType};
use crate::reader::NumberValue;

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
        let scheme = &self.definition.scheme;
        let one_types: FxHashMap<GenericId, Type> = (scheme.params.iter())
            .filter_map(|param| Some((param.id, self.one_type(param.id)?)))
            .collect();
        let params = (scheme.params.iter())
            .filter(|param| !one_types.contains_key(&param.id))
            .map(|param| GenericParam {
                bounds: (param.bounds.iter())
                    .map(|bound| bound.substituted(&one_types))
                    .collect(),
                ..param.clone()
            })
            .collect();
        let body = scheme.body.substitute(&one_types);
        self.pasted(params, body)
    }

    fn one_type(&self, generic: GenericId) -> Option<Type> {
        let literal = self.program.latest.typed().literal_generics.get(&generic)?;
        let default = Type::Primitive(literal.default_type());
        if self.uses.concrete(generic).any(|used| *used == default) {
            return Some(default);
        }
        Some(self.fitting_use(generic).cloned().unwrap_or(default))
    }

    fn fitting_use(&self, generic: GenericId) -> Option<&'a Type> {
        let unpinned = self.program.unpinned;
        let literal = unpinned.literal_for(generic, self.definition)?;
        let hold = LiteralHold::of(literal, unpinned, self.program.unpinned_flow.get());
        (self.uses.concrete(generic)).find(|used| hold.fits(used))
    }

    pub(super) fn with_type_parameters(&self) -> Option<PastedType> {
        let scheme = &self.definition.scheme;
        let params: Vec<GenericParam> = (scheme.params.iter())
            .map(|param| self.with_literal_bound(param))
            .collect();
        let generics = (params.iter())
            .map(|param| (param.id, param.clone()))
            .collect();
        let typed = self.program.latest.typed();
        let admissible = AdmissibleTypes::new(&generics, typed.declarations.traits().table());
        (typed.type_texts.value_and_operands_of(self.definition))
            .all(|expr| self.accepts_type_parameters(expr, &admissible))
            .then(|| self.pasted(params, scheme.body.clone()))
    }

    fn pasted(&self, params: Vec<GenericParam>, body: Type) -> PastedType {
        let scheme = Scheme {
            lifetimes: self.definition.scheme.lifetimes.clone(),
            params,
            body,
        };
        TypePaster::paste_scheme(self.program.display, &scheme)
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
        let literal = self.program.latest.typed().literal_generics.get(&generic)?;
        let accepted: Vec<Type> = PrimitiveType::all()
            .filter(|primitive| literal.accepts(*primitive))
            .map(Type::Primitive)
            .collect();
        let traits = self.program.latest.typed().declarations.traits().table();
        traits.implemented_exactly_by(&accepted).map(Bound::plain)
    }

    fn accepts_type_parameters(&self, expr: &TypedExpr, admissible: &AdmissibleTypes<'_>) -> bool {
        let numbers_fit = OpenNumbers::held_by(expr).fit_a_type_parameter(|number| {
            Self::fits_every_type(number.value, &admissible.of(number.generic))
        });
        numbers_fit
            && self.keeps_literal(expr)
            && (expr.children().into_iter())
                .all(|child| self.accepts_type_parameters(child, admissible))
    }

    fn keeps_literal(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                *function == self.definition.binding || !self.passes_literal_on(*function, &expr.ty)
            }
            _ => true,
        }
    }

    fn passes_literal_on(&self, function: BindingId, actual: &Type) -> bool {
        (self.program.latest.uses_of(function))
            .is_some_and(|entry| entry.target().gives_literal_a_type_parameter(actual))
    }

    fn fits_every_type(number: &NumberValue, admissible: &Admissible) -> bool {
        match admissible {
            Admissible::Unbounded => false,
            Admissible::Open(types) | Admissible::Closed(types) => {
                types.iter().all(|ty| LiteralFit::fits(number, ty))
            }
        }
    }
}
