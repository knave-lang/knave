use super::enclosing_bodies::EnclosingBodies;
use super::lexeme::Lexeme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WrittenUse {
    Lent,
    Discarded,
    Cloned,
    Moved,
    Unknown,
}

struct SurroundingText<'l, 't> {
    before: &'l [Lexeme<'t>],
    after: &'l [Lexeme<'t>],
}

impl WrittenUse {
    pub fn at(position: usize, lexemes: &[Lexeme<'_>]) -> Self {
        let text = SurroundingText::around(position, lexemes);
        if text.is_cloned() {
            Self::Cloned
        } else if text.is_called() || text.is_borrowed() {
            Self::Lent
        } else if text.is_discarded() {
            Self::Discarded
        } else if text.is_moved() {
            Self::Moved
        } else {
            Self::Unknown
        }
    }
}

impl<'l, 't> SurroundingText<'l, 't> {
    const GROUP_START: Lexeme<'static> = Lexeme::Symbol('(');
    const GROUP_END: Lexeme<'static> = Lexeme::Symbol(')');
    const REFERENCE: Lexeme<'static> = Lexeme::Symbol('&');
    const MUTABLE: Lexeme<'static> = Lexeme::Word("mut");
    const LET: Lexeme<'static> = Lexeme::Word("let");
    const ASSIGNMENT: Lexeme<'static> = Lexeme::Symbol('=');
    const TYPE_START: Lexeme<'static> = Lexeme::Symbol(':');
    const GENERICS_END: Lexeme<'static> = Lexeme::Symbol('>');
    const BANG: Lexeme<'static> = Lexeme::Symbol('!');
    const UNNAMED: Lexeme<'static> = Lexeme::Word("_");
    const CLONE: [Lexeme<'static>; 2] = [Lexeme::Symbol('.'), Lexeme::Word("clone")];

    fn around(position: usize, lexemes: &'l [Lexeme<'t>]) -> Self {
        let mut before = &lexemes[..position];
        let mut after = &lexemes[position + 1..];
        while let ([outside @ .., Self::GROUP_START], [Self::GROUP_END, rest @ ..]) =
            (before, after)
            && Self::may_group_a_value_after(outside)
        {
            (before, after) = (outside, rest);
        }
        Self { before, after }
    }

    fn may_group_a_value_after(outside: &[Lexeme<'_>]) -> bool {
        match outside {
            [.., Self::ASSIGNMENT, Self::GENERICS_END] => true,
            [.., Self::GENERICS_END] => false,
            [named @ .., Self::BANG] => EnclosingBodies::precedes_a_value(named.last()),
            _ => EnclosingBodies::precedes_a_value(outside.last()),
        }
    }

    fn is_cloned(&self) -> bool {
        self.after.starts_with(&Self::CLONE)
    }

    fn is_called(&self) -> bool {
        self.after.first() == Some(&Self::GROUP_START)
    }

    fn is_borrowed(&self) -> bool {
        self.ends_a_value()
            && matches!(
                self.before,
                [.., Self::REFERENCE] | [.., Self::REFERENCE, Self::MUTABLE]
            )
    }

    fn is_discarded(&self) -> bool {
        self.ends_a_statement()
            && match self.statement() {
                [Self::UNNAMED, Self::ASSIGNMENT] => true,
                [Self::LET, Self::UNNAMED, rest @ ..] => Self::is_a_type_and_a_value(rest),
                _ => false,
            }
    }

    fn is_moved(&self) -> bool {
        self.is_bound_to_a_name()
            || self.is_the_value_of_a_block()
            || self.is_an_item()
            || self.is_the_field_of_a_struct_literal()
            || (self.ends_a_value() && self.follows_a_way_out_or_closure_parameters())
    }

    fn is_bound_to_a_name(&self) -> bool {
        self.ends_a_statement()
            && match self.statement() {
                [Self::LET, Self::MUTABLE, Lexeme::Word(_), rest @ ..] => {
                    Self::is_a_type_and_a_value(rest)
                }
                [Self::LET, Lexeme::Word(_), rest @ ..] => Self::is_a_type_and_a_value(rest),
                _ => false,
            }
    }

    fn is_the_value_of_a_block(&self) -> bool {
        matches!(self.after.first(), None | Some(Lexeme::Symbol('}')))
            && matches!(
                self.before.last(),
                None | Some(Lexeme::Symbol('{' | '}' | ';'))
            )
    }

    fn is_an_item(&self) -> bool {
        matches!(self.before.last(), Some(Lexeme::Symbol('(' | '[' | ',')))
            && matches!(self.after.first(), Some(Lexeme::Symbol(')' | ']' | ',')))
            && matches!(self.opening_bracket(), Some('(' | '['))
    }

    fn is_the_field_of_a_struct_literal(&self) -> bool {
        self.opening_bracket() == Some('{')
            && matches!(self.after.first(), Some(Lexeme::Symbol(',' | '}')))
            && matches!(
                self.before,
                [
                    ..,
                    Lexeme::Symbol('{' | ','),
                    Lexeme::Word(_),
                    Self::TYPE_START
                ]
            )
    }

    fn follows_a_way_out_or_closure_parameters(&self) -> bool {
        matches!(
            self.before.last(),
            Some(Lexeme::Word("return" | "break") | Lexeme::Symbol('|'))
        )
    }

    fn ends_a_statement(&self) -> bool {
        self.after.first() == Some(&Lexeme::Symbol(';'))
    }

    fn ends_a_value(&self) -> bool {
        matches!(
            self.after.first(),
            None | Some(Lexeme::Symbol(')' | ']' | '}' | ',' | ';'))
        )
    }

    fn is_a_type_and_a_value(after_the_name: &[Lexeme<'_>]) -> bool {
        matches!(
            after_the_name,
            [Self::ASSIGNMENT] | [Self::TYPE_START, .., Self::ASSIGNMENT]
        )
    }

    fn statement(&self) -> &'l [Lexeme<'t>] {
        let start =
            self.last_open(|lexeme| matches!(lexeme, Lexeme::Symbol('(' | '[' | '{' | '}' | ';')));
        &self.before[start.map_or(0, |start| start + 1)..]
    }

    fn opening_bracket(&self) -> Option<char> {
        let opening = self.last_open(|lexeme| matches!(lexeme, Lexeme::Symbol('(' | '[' | '{')))?;
        match self.before[opening] {
            Lexeme::Symbol(bracket) => Some(bracket),
            _ => None,
        }
    }

    fn last_open(&self, is_sought: impl Fn(&Lexeme<'_>) -> bool) -> Option<usize> {
        let mut closed = 0_usize;
        (0..self.before.len()).rev().find(|position| {
            let lexeme = &self.before[*position];
            let found = closed == 0 && is_sought(lexeme);
            match lexeme {
                Lexeme::Symbol(')' | ']' | '}') => closed += 1,
                Lexeme::Symbol('(' | '[' | '{') => closed = closed.saturating_sub(1),
                _ => {}
            }
            found
        })
    }
}
