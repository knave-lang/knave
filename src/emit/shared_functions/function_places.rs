use crate::types::Type;

#[derive(Clone, Default)]
pub(in crate::emit) struct FunctionPlaces {
    places: Vec<Vec<usize>>,
}

impl From<Vec<Vec<usize>>> for FunctionPlaces {
    fn from(places: Vec<Vec<usize>>) -> Self {
        Self { places }
    }
}

impl From<FunctionPlaces> for Vec<Vec<usize>> {
    fn from(places: FunctionPlaces) -> Self {
        places.places
    }
}

impl FunctionPlaces {
    pub(in crate::emit) fn of(ty: &Type) -> Self {
        if matches!(ty, Type::Function(..)) {
            return Self::from(vec![Vec::new()]);
        }
        let mut places = Self::default();
        for (position, part) in ty.parts().into_iter().enumerate() {
            places.extend(Self::of(part).within(position));
        }
        places
    }

    pub(super) fn of_parts_of(holder: &Type) -> Self {
        let parts = holder.parts().into_iter().enumerate();
        let undecided = parts.filter(|(_, part)| part.holds_function());
        Self {
            places: undecided.map(|(position, _)| vec![position]).collect(),
        }
    }

    pub(in crate::emit) fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub(in crate::emit) fn reach_within(&self, whole: &[usize], place: &[usize]) -> bool {
        (self.places.iter())
            .any(|undecided| undecided.len() > whole.len() && place.starts_with(undecided))
    }

    pub(in crate::emit) fn extend(&mut self, other: Self) {
        self.places.extend(other.places);
    }

    pub(in crate::emit) fn within(self, part: usize) -> Self {
        self.moved(|place| vec![[&[part], place].concat()])
    }

    pub(in crate::emit) fn moved(
        &self,
        moved_places: impl Fn(&[usize]) -> Vec<Vec<usize>>,
    ) -> Self {
        let moved = self.places.iter().flat_map(|place| moved_places(place));
        Self {
            places: moved.collect(),
        }
    }
}
