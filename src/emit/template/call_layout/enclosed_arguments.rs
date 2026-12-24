use std::rc::Rc;

use crate::core::Piece;

#[derive(Clone, Default)]
pub struct EnclosedArguments {
    positions: Rc<[usize]>,
}

impl EnclosedArguments {
    pub fn of_pieces<'t>(texts: impl IntoIterator<Item = &'t [Piece]>) -> Self {
        Self {
            positions: texts.into_iter().flat_map(Self::within_braces).collect(),
        }
    }

    pub fn encloses(&self, position: usize) -> bool {
        self.positions.contains(&position)
    }

    fn within_braces(pieces: &[Piece]) -> Vec<usize> {
        let mut depth = 0_usize;
        let mut enclosed = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Literal(literal) => depth = Self::depth_after(depth, literal),
                Piece::Placeholder { index, .. } if depth > 0 => enclosed.push(*index),
                _ => {}
            }
        }
        enclosed
    }

    fn depth_after(depth: usize, literal: &str) -> usize {
        literal
            .chars()
            .fold(depth, |depth, character| match character {
                '{' => depth + 1,
                '}' => depth.saturating_sub(1),
                _ => depth,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::EnclosedArguments;
    use crate::core::ParsedTemplate;

    struct EnclosureFixture;

    impl EnclosureFixture {
        fn enclosed(texts: &[&str]) -> Vec<usize> {
            let parsed: Vec<ParsedTemplate> = (texts.iter())
                .map(|text| ParsedTemplate::parse(text).expect("a template"))
                .collect();
            let enclosed = EnclosedArguments::of_pieces(parsed.iter().map(ParsedTemplate::pieces));
            (0..3)
                .filter(|argument| enclosed.encloses(*argument))
                .collect()
        }
    }

    #[test]
    fn an_argument_within_the_braces_of_any_text_is_enclosed() {
        assert_eq!(EnclosureFixture::enclosed(&["{0} + {{ {1} }} + {2}"]), [1]);
        assert_eq!(EnclosureFixture::enclosed(&["{0} + {1}", "{{ {0} }}"]), [0]);
    }

    #[test]
    fn an_argument_within_parentheses_is_not_enclosed() {
        assert!(EnclosureFixture::enclosed(&["f(({0}, {1}))"]).is_empty());
    }
}
