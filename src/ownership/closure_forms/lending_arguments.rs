use super::borrowing_argument::BorrowingArgument;

pub(super) struct LendingArguments {
    arguments: Vec<BorrowingArgument>,
    may_hold_a_long_one: bool,
}

impl LendingArguments {
    pub(super) fn of(arguments: impl IntoIterator<Item = BorrowingArgument>) -> Self {
        let none = Self {
            arguments: Vec::new(),
            may_hold_a_long_one: false,
        };
        none.and(arguments)
    }

    pub(super) fn unknown() -> Self {
        Self::of([]).and_maybe_a_long_one()
    }

    pub(super) fn and(mut self, arguments: impl IntoIterator<Item = BorrowingArgument>) -> Self {
        for argument in arguments {
            if !self.arguments.contains(&argument) {
                self.arguments.push(argument);
            }
        }
        self
    }

    pub(super) fn and_maybe_a_long_one(self) -> Self {
        Self {
            may_hold_a_long_one: true,
            ..self
        }
    }

    pub(super) fn each(&self) -> impl Iterator<Item = BorrowingArgument> {
        self.arguments.iter().copied()
    }

    pub(super) fn may_hold_a_long_one(&self) -> bool {
        self.may_hold_a_long_one
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ownership::closure_forms::borrow_depth::BorrowDepth;
    use crate::ownership::closure_forms::passage::Passage;

    #[test]
    fn a_repeated_argument_lends_once() {
        let certain = BorrowingArgument {
            position: 0,
            depth: BorrowDepth::OUTERMOST,
            passage: Passage::Certain,
        };
        let possible = BorrowingArgument {
            passage: Passage::Possible,
            ..certain
        };
        let lending = LendingArguments::of([certain, certain, possible]).and([possible, certain]);
        assert_eq!(lending.each().count(), 2);
    }
}
