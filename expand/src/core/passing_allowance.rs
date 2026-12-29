use super::ArgumentPositions;
use super::passing_relaxation::PassingRelaxation;

#[derive(PartialEq, Eq, Hash)]
pub struct PassingAllowance {
    shared_references: ArgumentPositions,
    operands: ArgumentPositions,
}

impl PassingAllowance {
    pub fn new(shared_references: ArgumentPositions, operands: ArgumentPositions) -> Self {
        Self {
            shared_references,
            operands,
        }
    }

    pub fn exact(&self) -> Self {
        Self {
            shared_references: self.shared_references.clone(),
            operands: ArgumentPositions::default(),
        }
    }

    pub fn may_differ_as_operand(&self, argument: usize) -> bool {
        self.operands.holds(argument)
    }

    pub fn passes_shared_reference(&self, argument: usize) -> bool {
        self.shared_references.holds(argument)
    }

    pub fn relaxation(&self, argument: usize) -> PassingRelaxation {
        let shared_reference = self.shared_references.holds(argument);
        if self.operands.holds(argument) && shared_reference {
            PassingRelaxation::OperandSharedReference
        } else if self.operands.holds(argument) {
            PassingRelaxation::Operand
        } else if shared_reference {
            PassingRelaxation::SharedReference
        } else {
            PassingRelaxation::Exact
        }
    }
}
