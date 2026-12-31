use super::shared_places::SharedPlaces;
use crate::emit::closure_hold::ClosureHold;
use crate::emit::held_closures::HeldClosures;
use crate::types::Type;

pub(super) struct SharedLet {
    annotation: Type,
    places: SharedPlaces,
}

impl SharedLet {
    pub(super) fn new(annotation: Type, places: SharedPlaces) -> Self {
        Self { annotation, places }
    }

    pub(super) fn settled(&self, held: HeldClosures) -> HeldClosures {
        Self::settle(held, &self.places)
    }

    fn settle(held: HeldClosures, places: &SharedPlaces) -> HeldClosures {
        match held {
            HeldClosures::Closure(_) if places.holds_the_whole() => {
                HeldClosures::Closure(ClosureHold::Settled)
            }
            HeldClosures::Parts(parts) => {
                let parts = (parts.into_iter().enumerate())
                    .map(|(position, part)| Self::settle(part, &places.within(position)));
                HeldClosures::Parts(parts.collect())
            }
            _ => held,
        }
    }

    pub(super) fn annotation_over(&self, unshared: &Type) -> Type {
        Self::lay_over(&self.annotation, unshared, &self.places)
    }

    fn lay_over(shared: &Type, unshared: &Type, places: &SharedPlaces) -> Type {
        if places.holds_the_whole() {
            return shared.clone();
        }
        let mut shared_parts = shared.parts().into_iter().enumerate();
        unshared.map_parts(|part| {
            (shared_parts.next()).map_or_else(
                || part.clone(),
                |(position, shared)| Self::lay_over(shared, part, &places.within(position)),
            )
        })
    }
}
