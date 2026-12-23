use std::borrow::Borrow;
use std::collections::BTreeSet;

use super::ty::{Lifetime, Type};
use super::type_lifetimes::TypeLifetimes;

pub struct LifetimeTies;

impl LifetimeTies {
    pub fn lent_positions<P: Borrow<Type>>(parameters: &[P], result: &Type) -> Option<Vec<usize>> {
        let mut tied = BTreeSet::new();
        for output in TypeLifetimes::of(result).all() {
            tied.extend(Self::sources_of(output, parameters)?);
        }
        Some(tied.into_iter().collect())
    }

    fn sources_of<P: Borrow<Type>>(output: Lifetime, parameters: &[P]) -> Option<Vec<usize>> {
        let inputs: Vec<(usize, Lifetime)> = parameters
            .iter()
            .enumerate()
            .flat_map(|(position, parameter)| {
                TypeLifetimes::of(parameter.borrow())
                    .all()
                    .into_iter()
                    .map(move |lifetime| (position, lifetime))
            })
            .collect();
        match output {
            Lifetime::Written(_) => Some(
                inputs
                    .iter()
                    .filter(|(_, input)| *input == output)
                    .map(|(position, _)| *position)
                    .collect(),
            ),
            Lifetime::Elided | Lifetime::LentByCall => match inputs.as_slice() {
                [(position, _)] => Some(vec![*position]),
                _ => None,
            },
        }
    }
}
