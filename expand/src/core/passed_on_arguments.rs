use super::lexeme::Lexeme;
use super::piece::Piece;
use super::template::ParsedTemplate;
use super::template_lexemes::TemplateLexemes;

pub struct PassedOnArguments<'t> {
    template: &'t ParsedTemplate,
    lexemes: TemplateLexemes<'t>,
}

impl<'t> PassedOnArguments<'t> {
    const BINDING_REFERENCE: Lexeme<'static> = Lexeme::Word("ref");

    pub fn of(template: &'t ParsedTemplate) -> Self {
        Self {
            template,
            lexemes: TemplateLexemes::of(template.pieces()),
        }
    }

    pub fn contain(&self, argument: usize) -> bool {
        self.is_converted(argument) || self.is_only_moved(argument)
    }

    fn is_converted(&self, argument: usize) -> bool {
        (self.template.pieces().iter()).any(|piece| {
            matches!(piece, Piece::Placeholder { index, conversion: Some(_), .. } if *index == argument)
        })
    }

    fn is_only_moved(&self, argument: usize) -> bool {
        let lexemes = self.lexemes.in_order();
        !lexemes.contains(&Self::BINDING_REFERENCE)
            && (lexemes.iter())
                .position(|lexeme| *lexeme == Lexeme::Argument(argument))
                .is_some_and(|position| {
                    let surroundings = Surroundings::outside_groups(lexemes, position);
                    !surroundings.use_its_place()
                })
    }
}

struct Surroundings<'l, 't> {
    before: &'l [Lexeme<'t>],
    after: &'l [Lexeme<'t>],
}

impl<'l, 't> Surroundings<'l, 't> {
    const OPEN: Lexeme<'static> = Lexeme::Symbol('(');
    const CLOSE: Lexeme<'static> = Lexeme::Symbol(')');
    const DOT: Lexeme<'static> = Lexeme::Symbol('.');
    const CALL_OR_INDEX: [Lexeme<'static>; 2] = [Self::OPEN, Lexeme::Symbol('[')];
    const PLACE_PREFIXES: [Lexeme<'static>; 2] = [Lexeme::Symbol('&'), Lexeme::Symbol('*')];
    const MUTABLE: Lexeme<'static> = Lexeme::Word("mut");
    const VALUE_ENDS: [Lexeme<'static>; 3] =
        [Self::CLOSE, Lexeme::Symbol(']'), Lexeme::Symbol('?')];
    const WORDS_BEFORE_A_VALUE: [&'static str; 6] = ["else", "if", "in", "match", "mut", "return"];
    const MACRO: Lexeme<'static> = Lexeme::Symbol('!');
    const WRITING_MACROS: [&'static str; 2] = ["write", "writeln"];

    fn outside_groups(lexemes: &'l [Lexeme<'t>], position: usize) -> Self {
        let mut surroundings = Self {
            before: &lexemes[..position],
            after: &lexemes[position + 1..],
        };
        while let Some(outer) = surroundings.outside_a_group() {
            surroundings = outer;
        }
        surroundings
    }

    fn outside_a_group(&self) -> Option<Self> {
        let (open, before) = self.before.split_last()?;
        let (close, after) = self.after.split_first()?;
        let is_group = *open == Self::OPEN && *close == Self::CLOSE && !Self::ends_a_callee(before);
        is_group.then_some(Self { before, after })
    }

    fn use_its_place(&self) -> bool {
        self.start_an_access() || self.end_in_a_place_prefix() || self.name_a_write_target()
    }

    fn start_an_access(&self) -> bool {
        match self.after {
            [Self::DOT, next, ..] => *next != Self::DOT,
            [next, ..] => Self::CALL_OR_INDEX.contains(next),
            [] => false,
        }
    }

    fn end_in_a_place_prefix(&self) -> bool {
        match self.before {
            [.., Self::MUTABLE] => true,
            [before @ .., prefix] => {
                Self::PLACE_PREFIXES.contains(prefix) && !Self::ends_a_value(before)
            }
            [] => false,
        }
    }

    fn name_a_write_target(&self) -> bool {
        matches!(
            self.before,
            [.., Lexeme::Word(name), Self::MACRO, Self::OPEN] if Self::WRITING_MACROS.contains(name)
        )
    }

    fn ends_a_callee(before: &[Lexeme]) -> bool {
        match before {
            [name @ .., Self::MACRO] => Self::ends_a_value(name),
            _ => Self::ends_a_value(before),
        }
    }

    fn ends_a_value(before: &[Lexeme]) -> bool {
        (before.last()).is_some_and(|last| match last {
            Lexeme::Symbol(_) => Self::VALUE_ENDS.contains(last),
            Lexeme::Word(word) => !Self::WORDS_BEFORE_A_VALUE.contains(word),
            Lexeme::Argument(_) | Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::PassedOnArguments;
    use crate::core::ParsedTemplate;

    struct ArgumentFixture;

    impl ArgumentFixture {
        fn is_passed_on(text: &str) -> bool {
            let parsed = ParsedTemplate::parse(text).expect("a valid template");
            PassedOnArguments::of(&parsed).contain(1)
        }
    }

    #[test]
    fn an_operand_or_an_argument_of_a_call_is_passed_on() {
        for text in [
            "{0}.len() + {1}",
            "{0}.len() * {1}",
            "{0}.len() & {1}",
            "{0}[0] * ({1})",
            "2 * {1}",
            "{0}? * {1}",
            "-{1}",
            "{0}.extend({1})",
            "{0}.take({1}).len()",
            "{0}[{1}] = 2",
            "vec!({1}).len()",
            "{0}.drain({1}..).count()",
            "{0}[{index 1}] = 2",
            "crate::index({index 1}).max(2)",
            "{index 1}.max(2)",
            "write!({0}, \"{{}}\", {1})",
            "print!({1})",
            "{{ let mut kept = {1}; {0}.append(&mut kept); }}",
        ] {
            assert!(ArgumentFixture::is_passed_on(text), "{text}");
        }
    }

    #[test]
    fn an_argument_whose_place_the_text_uses_is_not_passed_on() {
        for text in [
            "{0}.len() + {1}.pop()",
            "({1}).pop()",
            "({1}.pop()) + {0}.len()",
            "!({1}).insert({0})",
            "return ({1}).pop()",
            "{0}[{1}[0]]",
            "{0}.len() + {1}.0",
            "{0}.len() + {1}(2)",
            "{0}.len() + {&1}.len()",
            "take(&{1})",
            "take(&mut ({1}))",
            "{{ if {0} {{ }} *{1} = 2; }}",
            "write!({1}, \"a\")",
            "std::writeln!({1}, \"a\")",
            "{{ let ref mut kept = {1}; kept.push({0}); }}",
            "match {1} {{ ref mut kept => kept.push({0}) }}",
            "{0}.pop()",
        ] {
            assert!(!ArgumentFixture::is_passed_on(text), "{text}");
        }
    }
}
