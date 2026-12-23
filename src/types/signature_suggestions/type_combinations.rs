use std::collections::VecDeque;

use rustc_hash::FxHashMap;

use crate::types::ty::{GenericId, Type};

pub(in crate::types) type OneTypes = FxHashMap<GenericId, Type>;

pub(in crate::types) struct TypeCombinations {
    types_in_order: Vec<(GenericId, Vec<Type>)>,
    waiting: VecDeque<Combination>,
}

struct Combination {
    one_types: OneTypes,
    unchanged: usize,
}

impl TypeCombinations {
    pub(in crate::types) fn new(types_in_order: Vec<(GenericId, Vec<Type>)>) -> Self {
        let preferred = Combination {
            one_types: (types_in_order.iter())
                .map(|(generic, types)| (*generic, types[0].clone()))
                .collect(),
            unchanged: types_in_order.len(),
        };
        Self {
            types_in_order,
            waiting: VecDeque::from([preferred]),
        }
    }

    fn wait_for_departures_from(&mut self, combination: &Combination) {
        for unchanged in (0..combination.unchanged).rev() {
            let (generic, types) = &self.types_in_order[unchanged];
            for ty in &types[1..] {
                let mut one_types = combination.one_types.clone();
                one_types.insert(*generic, ty.clone());
                self.waiting.push_back(Combination {
                    one_types,
                    unchanged,
                });
            }
        }
    }
}

impl Iterator for TypeCombinations {
    type Item = OneTypes;

    fn next(&mut self) -> Option<OneTypes> {
        let combination = self.waiting.pop_front()?;
        self.wait_for_departures_from(&combination);
        Some(combination.one_types)
    }
}

#[cfg(test)]
mod tests {
    use super::TypeCombinations;
    use crate::core::PrimitiveType;
    use crate::types::ty::{GenericId, Type};

    struct CombinationsFixture;

    impl CombinationsFixture {
        fn in_order() -> Vec<[PrimitiveType; 2]> {
            let [parameter, result] = [0, 1].map(GenericId::new);
            let types_in_order = vec![
                (
                    parameter,
                    Self::types([PrimitiveType::U8, PrimitiveType::I64]),
                ),
                (
                    result,
                    Self::types([PrimitiveType::I64, PrimitiveType::F64]),
                ),
            ];
            TypeCombinations::new(types_in_order)
                .map(|one_types| {
                    [parameter, result].map(|generic| Self::primitive(&one_types[&generic]))
                })
                .collect()
        }

        fn primitive(ty: &Type) -> PrimitiveType {
            match ty {
                Type::Primitive(primitive) => *primitive,
                _ => panic!("each type is a primitive"),
            }
        }

        fn types(primitives: [PrimitiveType; 2]) -> Vec<Type> {
            primitives.map(Type::Primitive).to_vec()
        }
    }

    #[test]
    fn the_result_departs_first_and_both_literals_depart_last() {
        assert_eq!(
            CombinationsFixture::in_order(),
            [
                [PrimitiveType::U8, PrimitiveType::I64],
                [PrimitiveType::U8, PrimitiveType::F64],
                [PrimitiveType::I64, PrimitiveType::I64],
                [PrimitiveType::I64, PrimitiveType::F64],
            ]
        );
    }
}
