use super::piece::Piece;

pub struct SeparatedUses {
    pieces: Vec<Piece>,
}

impl SeparatedUses {
    pub fn new(pieces: &[Piece], uses_by_argument: &[usize]) -> Self {
        let mut next_position = uses_by_argument.len();
        let mut pieces = pieces.to_vec();
        for (argument, uses) in uses_by_argument.iter().enumerate() {
            let later_uses = pieces
                .iter_mut()
                .filter_map(Self::placeholder_position)
                .filter(|position| **position == argument)
                .take(*uses)
                .skip(1);
            for position in later_uses {
                *position = next_position;
                next_position += 1;
            }
        }
        Self { pieces }
    }

    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    fn placeholder_position(piece: &mut Piece) -> Option<&mut usize> {
        match piece {
            Piece::Placeholder { index, .. } => Some(index),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SeparatedUses;
    use crate::core::{ParsedTemplate, Piece};

    struct UsesFixture;

    impl UsesFixture {
        fn separated(text: &str, uses_by_argument: &[usize]) -> String {
            let parsed = ParsedTemplate::parse(text).expect("a template");
            SeparatedUses::new(parsed.pieces(), uses_by_argument)
                .pieces()
                .iter()
                .map(Piece::written)
                .collect()
        }
    }

    #[test]
    fn numbers_later_uses_after_the_arguments_in_argument_order() {
        assert_eq!(
            UsesFixture::separated("{1} {0} {&1} {0} {1}", &[2, 3]),
            "{1} {0} {&3} {2} {4}"
        );
    }

    #[test]
    fn keeps_the_number_of_an_argument_that_shares_its_uses() {
        assert_eq!(
            UsesFixture::separated("*{0} += {1} + {1}; *{0}", &[1, 2]),
            "*{0} += {1} + {2}; *{0}"
        );
    }
}
