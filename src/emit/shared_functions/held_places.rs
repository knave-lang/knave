use super::held_function::HeldFunction;
use super::shared_places::SharedPlaces;

#[derive(Clone, Copy)]
pub(in crate::emit) struct HeldPlaces<'h> {
    functions: &'h [HeldFunction],
}

impl<'h> HeldPlaces<'h> {
    pub(super) fn of(functions: &'h [HeldFunction]) -> Self {
        Self { functions }
    }

    pub(in crate::emit) fn all(self) -> impl Iterator<Item = &'h [usize]> {
        self.functions.iter().map(HeldFunction::place)
    }

    pub(in crate::emit) fn clashing(self) -> Vec<Vec<usize>> {
        let clashing = (self.functions.iter()).filter(|held| self.clash_with(held));
        clashing.map(|held| held.place().to_vec()).collect()
    }

    pub(super) fn shared_with(self, entered: HeldPlaces<'_>) -> SharedPlaces {
        let shared = (entered.functions.iter())
            .filter(|held| self.clash_with(held) && self.take_expected_type_at(held.place()))
            .map(|held| held.place().to_vec());
        SharedPlaces::new(shared.collect())
    }

    pub(super) fn begin_apart_from(self, other: HeldPlaces<'_>, place: &[usize]) -> bool {
        (self.first_at(place)).is_some_and(|first| other.clash_with(first))
    }

    pub(in crate::emit) fn begin_as_pointer_at(self, place: &[usize]) -> bool {
        (self.first_at(place)).is_some_and(HeldFunction::is_pointer)
    }

    pub(in crate::emit) fn begin_as_item_at(self, place: &[usize]) -> bool {
        (self.first_at(place)).is_some_and(|first| !first.is_pointer())
    }

    fn take_expected_type_at(self, place: &[usize]) -> bool {
        (self.first_at(place)).is_some_and(HeldFunction::takes_expected_type)
    }

    fn first_at(self, place: &[usize]) -> Option<&'h HeldFunction> {
        self.functions.iter().find(|held| held.place() == place)
    }

    fn clash_with(self, held: &HeldFunction) -> bool {
        self.functions.iter().any(|other| other.clashes_with(held))
    }
}
