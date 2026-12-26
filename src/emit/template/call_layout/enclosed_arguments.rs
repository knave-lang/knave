use std::rc::Rc;

use super::text_ahead::TextAhead;
use crate::core::Piece;

#[derive(Clone, Default)]
pub struct EnclosedArguments {
    enclosed: Rc<[usize]>,
    named: Rc<[usize]>,
}

impl EnclosedArguments {
    pub fn of_pieces<'t>(texts: impl IntoIterator<Item = &'t [Piece]>) -> Self {
        let mut placeholders = EnclosedPlaceholders::default();
        for pieces in texts {
            placeholders.read(pieces);
        }
        Self {
            enclosed: placeholders.enclosed.into(),
            named: placeholders.named.into(),
        }
    }

    pub fn encloses(&self, position: usize) -> bool {
        self.enclosed.contains(&position)
    }

    pub fn are_empty(&self) -> bool {
        self.enclosed.is_empty()
    }

    pub fn names(&self, position: usize) -> bool {
        self.named.contains(&position)
    }
}

#[derive(Default)]
struct EnclosedPlaceholders {
    enclosed: Vec<usize>,
    named: Vec<usize>,
}

impl EnclosedPlaceholders {
    fn read(&mut self, pieces: &[Piece]) {
        let mut ahead = TextAhead::default();
        for piece in pieces {
            match piece {
                Piece::Literal(literal) => ahead.extend_with(literal),
                Piece::Placeholder { index, .. } => {
                    self.place(*index, &ahead);
                    ahead.extend_with(TextAhead::ARGUMENT);
                }
                _ => {}
            }
        }
    }

    fn place(&mut self, index: usize, ahead: &TextAhead) {
        if ahead.is_within_braces() {
            self.enclosed.push(index);
            if ahead.may_name_a_borrow() {
                self.named.push(index);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EnclosedArguments;
    use crate::core::ParsedTemplate;

    struct EnclosureFixture;

    impl EnclosureFixture {
        fn enclosed(texts: &[&str]) -> Vec<usize> {
            Self::positions(texts, EnclosedArguments::encloses)
        }

        fn named(text: &str) -> Vec<usize> {
            Self::positions(&[text], EnclosedArguments::names)
        }

        fn positions(
            texts: &[&str],
            holds: impl Fn(&EnclosedArguments, usize) -> bool,
        ) -> Vec<usize> {
            let parsed: Vec<ParsedTemplate> = (texts.iter())
                .map(|text| ParsedTemplate::parse(text).expect("a template"))
                .collect();
            let enclosed = EnclosedArguments::of_pieces(parsed.iter().map(ParsedTemplate::pieces));
            (0..3)
                .filter(|argument| holds(&enclosed, *argument))
                .collect()
        }
    }

    #[test]
    fn an_argument_within_the_braces_of_any_text_is_enclosed() {
        assert_eq!(EnclosureFixture::enclosed(&["{0} + {{ {1} }} + {2}"]), [1]);
        assert_eq!(EnclosureFixture::enclosed(&["{0} + {1}", "{{ {0} }}"]), [0]);
    }

    #[test]
    fn only_an_enclosed_argument_after_a_let_is_named() {
        assert_eq!(
            EnclosureFixture::named("{{ f({0}); let a = {1}; a }} + {2}"),
            [1]
        );
    }

    #[test]
    fn an_argument_within_parentheses_is_not_enclosed() {
        assert!(EnclosureFixture::enclosed(&["f(({0}, {1}))"]).is_empty());
    }
}
