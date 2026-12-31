use super::held_function::HeldFunction;
use super::shared_places::SharedPlaces;
use crate::emit::written_values::FunctionSource;

#[derive(Clone, Default)]
pub(super) struct HeldFunctions {
    functions: Vec<HeldFunction>,
}

impl HeldFunctions {
    pub(super) fn bare(source: FunctionSource) -> Self {
        Self {
            functions: vec![HeldFunction::bare(source)],
        }
    }

    pub(super) fn joined(parts: impl Iterator<Item = Option<Self>>) -> Option<Self> {
        let parts: Vec<Self> = parts.collect::<Option<_>>()?;
        Some(Self {
            functions: parts.into_iter().flat_map(|part| part.functions).collect(),
        })
    }

    pub(super) fn extend(&mut self, other: Self) {
        self.functions.extend(other.functions);
    }

    pub(super) fn within(self, part: usize) -> Self {
        self.moved(|place| Some([&[part], place].concat()))
    }

    pub(super) fn moved(self, moved_place: impl Fn(&[usize]) -> Option<Vec<usize>>) -> Self {
        let functions = (self.functions.into_iter()).filter_map(|function| {
            let place = moved_place(function.place())?;
            Some(function.moved_to(place))
        });
        Self {
            functions: functions.collect(),
        }
    }

    pub(super) fn with_different_items_joined(self) -> Self {
        let mut bare_items = self.functions.iter().filter(|held| held.place().len() == 1);
        if !bare_items.any(|held| self.clashes_with(held)) {
            return self;
        }
        Self {
            functions: (self.functions.into_iter())
                .map(HeldFunction::into_pointer)
                .collect(),
        }
    }

    pub(super) fn places_shared_with(&self, entered: &Self) -> SharedPlaces {
        let shared = (entered.functions.iter())
            .filter(|held| self.clashes_with(held) && self.begin_as_item(held))
            .map(|held| held.place().to_vec());
        SharedPlaces::new(shared.collect())
    }

    fn clashes_with(&self, held: &HeldFunction) -> bool {
        self.functions.iter().any(|other| other.clashes_with(held))
    }

    fn begin_as_item(&self, held: &HeldFunction) -> bool {
        (self.functions.iter())
            .find(|other| other.place() == held.place())
            .is_some_and(|first| !first.is_pointer())
    }
}
