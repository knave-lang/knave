use rustc_hash::FxHashMap;

use super::carried_type::CarriedType;
use super::collected_function::CollectedFunction;
use super::collected_use::CollectedUse;
use super::own_types::OwnTypes;
use super::passing_path::PassingPath;
use super::passing_step::PassingStep;
use super::type_carrier::TypeCarrier;
use super::type_origin::TypeOrigin;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct TypeOrigins<'t> {
    own_types: OwnTypes<'t>,
    by_literal: FxHashMap<GenericId, Vec<TypeOrigin>>,
}

impl<'t> TypeOrigins<'t> {
    pub(in crate::types) fn new(own_types: OwnTypes<'t>) -> Self {
        Self {
            own_types,
            by_literal: FxHashMap::default(),
        }
    }

    pub(in crate::types) fn of(&self, literal: GenericId) -> &[TypeOrigin] {
        (self.by_literal.get(&literal)).map_or(&[], Vec::as_slice)
    }

    pub(in crate::types) fn record(&mut self, group: &[CollectedFunction<'_>]) {
        let mut found: FxHashMap<GenericId, Vec<TypeOrigin>> = FxHashMap::default();
        for member in group {
            for literal in member.target.literals().iter() {
                let origins = found.entry(literal).or_default();
                for used in member.uses {
                    (self.brought_by(used, literal, member).into_iter())
                        .for_each(|origin| Self::keep_first(origin, origins));
                }
            }
        }
        self.by_literal.extend(found);
    }

    fn brought_by(
        &self,
        used: &CollectedUse<'_>,
        literal: GenericId,
        callee: &CollectedFunction<'_>,
    ) -> Vec<TypeOrigin> {
        let given = callee.target.types_given(&used.site.actual);
        let Some(ty) = given.given_to(literal) else {
            return Vec::new();
        };
        let argument = used.argument_for(literal, callee.target, &self.own_types);
        if let Type::Generic(generic) = ty
            && let Some(origins) = self.by_literal.get(generic)
        {
            let step = PassingStep {
                caller: used.site.enclosing,
                callee: callee.function,
                local: argument.and_then(|argument| argument.passed_local()),
            };
            return origins.iter().map(|origin| origin.through(step)).collect();
        }
        let carried = match argument {
            Some(argument) => Some(argument.carried()),
            None => Self::carried_without_argument(used, (literal, ty), callee),
        };
        (carried.into_iter())
            .map(|carried| Self::first_origin(carried, ty, callee))
            .collect()
    }

    fn first_origin(carried: CarriedType, ty: &Type, callee: &CollectedFunction<'_>) -> TypeOrigin {
        TypeOrigin {
            ty: ty.clone(),
            carried,
            function: callee.function,
            path: PassingPath::default(),
        }
    }

    fn carried_without_argument(
        used: &CollectedUse<'_>,
        (literal, ty): (GenericId, &Type),
        callee: &CollectedFunction<'_>,
    ) -> Option<CarriedType> {
        let mut carried = used.carried(literal, callee.target)?;
        let takes_default = callee.target.literals().defaults_to(literal, ty);
        if carried.carrier == TypeCarrier::CallResult && takes_default {
            carried.carrier = TypeCarrier::Default;
        }
        Some(carried)
    }

    fn keep_first(origin: TypeOrigin, origins: &mut Vec<TypeOrigin>) {
        match origins.iter_mut().find(|known| known.ty == origin.ty) {
            Some(known) if origin.precedes(known) => *known = origin,
            Some(_) => {}
            None => origins.push(origin),
        }
    }
}
