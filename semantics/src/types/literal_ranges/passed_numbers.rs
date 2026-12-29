use rustc_hash::FxHashMap;

use crate::core::PrimitiveType;
use crate::types::admissible::Admissible;
use crate::types::admissible_types::AdmissibleTypes;
use crate::types::function_uses::DefinitionUses;
use crate::types::ty::{GenericId, Type};

pub(super) struct PassedNumbers<'p> {
    uses: &'p DefinitionUses,
    admissible: AdmissibleTypes<'p>,
    by_literal: FxHashMap<GenericId, Vec<PrimitiveType>>,
}

impl<'p> PassedNumbers<'p> {
    pub(super) fn new(uses: &'p DefinitionUses, admissible: AdmissibleTypes<'p>) -> Self {
        Self {
            uses,
            admissible,
            by_literal: FxHashMap::default(),
        }
    }

    pub(super) fn to(&mut self, literal: GenericId) -> &[PrimitiveType] {
        if !self.by_literal.contains_key(&literal) {
            let passed = self.collected(literal);
            self.by_literal.insert(literal, passed);
        }
        &self.by_literal[&literal]
    }

    fn collected(&self, literal: GenericId) -> Vec<PrimitiveType> {
        let mut passed = Vec::new();
        let sharing = self.uses.functions_over(literal).iter();
        for function in sharing.filter_map(|function| self.uses.of(*function)) {
            for (_, used) in function.uses_of(literal) {
                for ty in used.traced(literal).unwrap_or_default() {
                    self.include(ty, &mut passed);
                }
            }
        }
        passed
    }

    fn include(&self, ty: &Type, passed: &mut Vec<PrimitiveType>) {
        match ty {
            Type::Primitive(primitive) if passed.contains(primitive) => {}
            Type::Primitive(primitive) => passed.push(*primitive),
            _ => passed.extend(self.of_type(ty)),
        }
    }

    pub(super) fn of_type(&self, passed: &Type) -> Vec<PrimitiveType> {
        match passed {
            Type::Primitive(primitive) => vec![*primitive],
            Type::Generic(generic) => match self.admissible.of(*generic) {
                Admissible::Open(types) | Admissible::Closed(types) => Self::if_all_numbers(&types),
                Admissible::Unbounded => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn if_all_numbers(types: &[Type]) -> Vec<PrimitiveType> {
        let numbers: Option<Vec<PrimitiveType>> = (types.iter())
            .map(|ty| match ty {
                Type::Primitive(primitive) if primitive.is_integer() || primitive.is_float() => {
                    Some(*primitive)
                }
                _ => None,
            })
            .collect();
        numbers.unwrap_or_default()
    }
}
