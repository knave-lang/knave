pub struct EarlyPositions {
    in_order: Vec<usize>,
    taken_mutably: Vec<usize>,
    beside_a_loan: Vec<usize>,
}

impl EarlyPositions {
    pub(super) fn only_beside_a_loan(beside_a_loan: Vec<usize>) -> Self {
        Self {
            in_order: beside_a_loan.clone(),
            taken_mutably: Vec::new(),
            beside_a_loan,
        }
    }

    pub(super) fn in_order_with(self, in_order: Vec<usize>, taken_mutably: Vec<usize>) -> Self {
        Self {
            in_order,
            taken_mutably,
            ..self
        }
    }

    pub(super) fn are_none(&self) -> bool {
        self.in_order.is_empty()
    }

    pub fn in_order(&self) -> &[usize] {
        &self.in_order
    }

    pub fn taken_mutably(&self) -> &[usize] {
        &self.taken_mutably
    }

    pub fn into_those_beside_a_loan(self) -> Vec<usize> {
        self.beside_a_loan
    }
}
