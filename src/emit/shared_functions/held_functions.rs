use super::function_places::FunctionPlaces;
use super::held_function::HeldFunction;
use super::held_places::HeldPlaces;
use super::sources::FunctionSource;

#[derive(Clone, Default)]
pub(in crate::emit) struct HeldFunctions {
    functions: Vec<HeldFunction>,
    undecided: FunctionPlaces,
}

impl From<FunctionSource> for HeldFunctions {
    fn from(source: FunctionSource) -> Self {
        Self {
            functions: vec![source.into()],
            undecided: FunctionPlaces::default(),
        }
    }
}

impl From<FunctionPlaces> for HeldFunctions {
    fn from(undecided: FunctionPlaces) -> Self {
        Self {
            functions: Vec::new(),
            undecided,
        }
    }
}

impl HeldFunctions {
    pub(super) fn joined(parts: impl Iterator<Item = Option<Self>>) -> Option<Self> {
        let mut joined = Self::default();
        for part in parts {
            joined.join(part?);
        }
        Some(joined)
    }

    fn join(&mut self, part: Self) {
        for held in part.functions {
            if self.are_changed_by(&held) {
                self.functions.push(held);
            }
        }
        self.undecided.extend(part.undecided);
    }

    fn are_changed_by(&self, later: &HeldFunction) -> bool {
        let mut earlier = (self.functions.iter()).filter(|held| held.place() == later.place());
        match (earlier.next(), earlier.next()) {
            (None, _) => true,
            (Some(only), None) => only.clashes_with(later),
            (Some(_), Some(_)) => false,
        }
    }

    pub(super) fn extend(&mut self, other: Self) {
        self.functions.extend(other.functions);
        self.undecided.extend(other.undecided);
    }

    pub(super) fn within(self, part: usize) -> Self {
        self.moved(|place| vec![[&[part], place].concat()])
    }

    pub(super) fn moved(self, moved_places: impl Fn(&[usize]) -> Vec<Vec<usize>>) -> Self {
        let functions = self.functions.iter().flat_map(|function| {
            (moved_places(function.place()).into_iter()).map(|place| function.moved_to(place))
        });
        Self {
            functions: functions.collect(),
            undecided: self.undecided.moved(moved_places),
        }
    }

    pub(super) fn coerced_at(self, place: &[usize]) -> Self {
        if self.places().clashing().iter().any(|clash| clash == place) {
            self.map(HeldFunction::into_pointer)
        } else {
            self
        }
    }

    pub(super) fn typed_by_arguments(self) -> Self {
        self.map(HeldFunction::typed_by_arguments)
    }

    fn map(self, change: impl Fn(HeldFunction) -> HeldFunction) -> Self {
        Self {
            functions: self.functions.into_iter().map(change).collect(),
            ..self
        }
    }

    pub(in crate::emit) fn places(&self) -> HeldPlaces<'_> {
        HeldPlaces::from((self.functions.as_slice(), &self.undecided))
    }
}
