use crate::types::{Type, TypeVar};

pub(super) struct SlotView;

impl SlotView {
    pub(super) fn element(holder: &Type, depth: usize) -> Type {
        let element = (0..depth).fold(holder.referent(), |held, _| {
            held.referent().parts().last().copied().unwrap_or(held)
        });
        element.clone()
    }

    pub(super) fn is_filled_by_holders(result: &Type) -> bool {
        (result.parts().into_iter())
            .any(|part| !matches!(part, Type::Var(_)) && !Self::slots_in(part).is_empty())
    }

    pub(super) fn slots_in(shape: &Type) -> Vec<TypeVar> {
        match shape {
            Type::Var(slot) => vec![*slot],
            _ => shape.parts().into_iter().flat_map(Self::slots_in).collect(),
        }
    }
}
