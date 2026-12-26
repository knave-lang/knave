use rustc_hash::FxHashMap;

use super::value_part::{PartStep, ValuePart};
use crate::core::{BindingId, RustTemplate, TypeExpr, TypeExprKind};
use crate::types::declared_types::EnumCases;
use crate::types::scheme_bindings::SchemeBindings;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(super) struct PassedPart<'p> {
    program: &'p TypedProgram,
    result: &'p Type,
    generics: FxHashMap<GenericId, Type>,
}

impl<'p> PassedPart<'p> {
    pub(super) fn through(
        program: &'p TypedProgram,
        function: &'p TypedDefinition,
        instantiated: &Type,
    ) -> Option<Self> {
        let Type::Function(_, _, result) = &function.scheme.body else {
            return None;
        };
        Some(Self {
            program,
            result,
            generics: SchemeBindings::new(function).by_generic(instantiated),
        })
    }

    pub(super) fn keeps_each_argument_whole(template: &RustTemplate) -> bool {
        let is_whole = |parameter: &TypeExpr| matches!(parameter.kind(), TypeExprKind::Named(_, held) if held.is_empty());
        matches!(
            template.type_expr.where_body().kind(),
            TypeExprKind::Function(_, parameters, _) if parameters.iter().all(is_whole)
        )
    }

    pub(super) fn behind(&self, read: &ValuePart) -> ValuePart {
        self.behind_declared(self.result, read)
    }

    fn behind_declared(&self, declared: &Type, read: &ValuePart) -> ValuePart {
        let Some((step, inner)) = read.split_outermost() else {
            return ValuePart::default();
        };
        match (declared, step) {
            (Type::Generic(_), _) => ValuePart::of_any(self.instantiated(declared)).of_part(read),
            (Type::Named(_, arguments), PartStep::Held(holder, position)) => {
                (self.held_types(*holder, arguments).get(*position))
                    .map_or_else(ValuePart::default, |held| {
                        self.behind_declared(held, &inner)
                    })
            }
            (_, PartStep::Inside(sought)) if !self.builds(declared, sought) => read.clone(),
            _ => ValuePart::default(),
        }
    }

    fn builds(&self, declared: &Type, sought: &Type) -> bool {
        !matches!(declared, Type::Generic(_))
            && (self.instantiated(declared) == *sought
                || (declared.parts().into_iter()).any(|part| self.builds(part, sought)))
    }

    fn held_types(&self, holder: BindingId, arguments: &[Type]) -> Vec<Type> {
        let types = self.program.declarations.types();
        match types.structs().get(holder) {
            Some(structure) => (structure.instantiated_fields(arguments).into_iter())
                .map(|(_, field)| field)
                .collect(),
            None => EnumCases::new(types, &self.program.bindings).payload_of(holder, arguments),
        }
    }

    fn instantiated(&self, declared: &Type) -> Type {
        declared.substitute(&self.generics)
    }
}
