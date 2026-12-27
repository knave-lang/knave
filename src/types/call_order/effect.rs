use super::loan_place::LoanPlace;

pub(super) enum Effect {
    Changes(LoanPlace),
    Copies(LoanPlace),
    Borrows(LoanPlace),
    Shows,
    Leaves,
}

impl Effect {
    pub(super) fn of_a_closure_body(self) -> Option<Self> {
        (!matches!(self, Self::Leaves)).then_some(self)
    }

    pub(super) fn of_a_captured_closure(self) -> Self {
        match self {
            Self::Copies(place) => Self::Borrows(place),
            effect => effect,
        }
    }

    pub(super) fn of_a_called_function(self) -> Option<Self> {
        matches!(self, Self::Shows).then_some(self)
    }
}
