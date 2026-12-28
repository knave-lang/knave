pub struct EarlyPositions {
    beside_a_loan: Vec<usize>,
    in_order: Vec<usize>,
}

impl EarlyPositions {
    pub(super) fn new(beside_a_loan: Vec<usize>, in_order: Vec<usize>) -> Self {
        Self {
            beside_a_loan,
            in_order,
        }
    }

    pub(super) fn are_none(&self) -> bool {
        self.in_order.is_empty()
    }

    pub fn moving_no_drop(self, drops_visibly: impl FnOnce() -> bool) -> Vec<usize> {
        if self.in_order != self.beside_a_loan && drops_visibly() {
            self.beside_a_loan
        } else {
            self.in_order
        }
    }
}
