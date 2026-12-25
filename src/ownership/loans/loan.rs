use super::lending::Lending;
use super::lent_temporary_value::LentTemporaryValue;
use super::point_id::PointId;

pub struct Loan {
    lent: Lent,
    made_at: PointId,
}

enum Lent {
    Place(Lending),
    Temporary(LentTemporaryValue),
}

impl Loan {
    pub fn of_place(lending: Lending, made_at: PointId) -> Self {
        Self {
            lent: Lent::Place(lending),
            made_at,
        }
    }

    pub fn of_temporary(temporary: LentTemporaryValue, made_at: PointId) -> Self {
        Self {
            lent: Lent::Temporary(temporary),
            made_at,
        }
    }

    pub fn lending(&self) -> Option<&Lending> {
        match &self.lent {
            Lent::Place(lending) => Some(lending),
            Lent::Temporary(_) => None,
        }
    }

    pub fn temporary(&self) -> Option<LentTemporaryValue> {
        match self.lent {
            Lent::Place(_) => None,
            Lent::Temporary(temporary) => Some(temporary),
        }
    }

    pub fn made_at(&self) -> PointId {
        self.made_at
    }
}
