use std::collections::BTreeSet;

use super::lexeme::Lexeme;
use super::placeholder_order::PlaceholderOrder;
use super::template::ParsedTemplate;
use super::template_lexemes::TemplateLexemes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgumentUse {
    Lent,
    Cloned,
    Unknown,
    Taken,
    TakenInside,
    TakenTwice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SingleUse {
    Lent,
    Unknown,
    TakenAt(usize),
    Cloned,
}

pub struct ArgumentUses<'t> {
    template: &'t ParsedTemplate,
    lexemes: Vec<Lexeme<'t>>,
}

impl<'t> ArgumentUses<'t> {
    const REFERENCE: Lexeme<'static> = Lexeme::Symbol('&');
    const MUTABLE: Lexeme<'static> = Lexeme::Word("mut");
    const CLONE: [Lexeme<'static>; 2] = [Lexeme::Symbol('.'), Lexeme::Word("clone")];
    const MOVE: Lexeme<'static> = Lexeme::Word("move");
    const PARAMETERS: Lexeme<'static> = Lexeme::Symbol('|');
    const GROUP_START: Lexeme<'static> = Lexeme::Symbol('(');
    const GROUP_END: Lexeme<'static> = Lexeme::Symbol(')');

    pub fn of(template: &'t ParsedTemplate) -> Self {
        Self {
            template,
            lexemes: TemplateLexemes::of(template.pieces()).in_code,
        }
    }

    pub fn strongest(&self, argument: usize) -> ArgumentUse {
        if self.template.borrows(argument) {
            return ArgumentUse::Lent;
        }
        let uses = self.uses_of(argument);
        match Self::takers(&uses) {
            0 => Self::strongest_without_a_taker(&uses),
            1 if uses.contains(&SingleUse::Cloned) => ArgumentUse::TakenTwice,
            1 if self.is_written_inside_a_moving_closure(argument) => ArgumentUse::TakenInside,
            1 => ArgumentUse::Taken,
            _ => ArgumentUse::TakenTwice,
        }
    }

    fn uses_of(&self, argument: usize) -> Vec<SingleUse> {
        (self.positions_of(argument))
            .map(|position| self.use_at(position))
            .collect()
    }

    fn positions_of(&self, argument: usize) -> impl Iterator<Item = usize> {
        (0..self.lexemes.len())
            .filter(move |position| self.lexemes[*position] == Lexeme::Argument(argument))
    }

    fn strongest_without_a_taker(uses: &[SingleUse]) -> ArgumentUse {
        if uses.contains(&SingleUse::Unknown) {
            ArgumentUse::Unknown
        } else if uses.contains(&SingleUse::Cloned) {
            ArgumentUse::Cloned
        } else {
            ArgumentUse::Lent
        }
    }

    fn is_written_inside_a_moving_closure(&self, argument: usize) -> bool {
        !PlaceholderOrder::of(self.template).repeats_or_reorders_arguments()
            && (self.positions_of(argument))
                .any(|position| self.moving_closure_around(position).is_some())
    }

    fn takers(uses: &[SingleUse]) -> usize {
        let taken_at: BTreeSet<usize> = (uses.iter())
            .filter_map(|single| match single {
                SingleUse::TakenAt(position) => Some(*position),
                _ => None,
            })
            .collect();
        taken_at.len()
    }

    fn use_at(&self, position: usize) -> SingleUse {
        let (before, after) = self.around_groups(position);
        if after.starts_with(&Self::CLONE) {
            return SingleUse::Cloned;
        }
        if let Some(closure) = self.moving_closure_around(position) {
            return SingleUse::TakenAt(closure);
        }
        match after.first() {
            Some(&Self::GROUP_START) => SingleUse::Lent,
            next if !Self::ends_a_value(next) => SingleUse::Unknown,
            _ if Self::ends_with_a_reference(before) => SingleUse::Lent,
            _ if Self::starts_a_value(before.last()) => SingleUse::TakenAt(position),
            _ => SingleUse::Unknown,
        }
    }

    fn around_groups(&self, position: usize) -> (&[Lexeme<'t>], &[Lexeme<'t>]) {
        let mut before = &self.lexemes[..position];
        let mut after = &self.lexemes[position + 1..];
        while let ([outside @ .., Self::GROUP_START], [Self::GROUP_END, rest @ ..]) =
            (before, after)
            && !Self::ends_a_callee(outside.last())
        {
            (before, after) = (outside, rest);
        }
        (before, after)
    }

    fn ends_a_callee(lexeme: Option<&Lexeme<'_>>) -> bool {
        matches!(
            lexeme,
            Some(Lexeme::Word(_) | Lexeme::Argument(_) | Lexeme::Symbol(')' | ']' | '>' | '!'))
        )
    }

    fn ends_with_a_reference(before: &[Lexeme<'_>]) -> bool {
        matches!(
            before,
            [.., Self::REFERENCE] | [.., Self::REFERENCE, Self::MUTABLE]
        )
    }

    fn starts_a_value(lexeme: Option<&Lexeme<'_>>) -> bool {
        matches!(
            lexeme,
            None | Some(
                Lexeme::Symbol('(' | '[' | '{' | '}' | ',' | ';' | ':' | '=' | '>' | '|')
                    | Lexeme::Word("return" | "break")
            )
        )
    }

    fn ends_a_value(lexeme: Option<&Lexeme<'_>>) -> bool {
        matches!(
            lexeme,
            None | Some(Lexeme::Symbol(')' | ']' | '}' | ',' | ';'))
        )
    }

    fn moving_closure_around(&self, position: usize) -> Option<usize> {
        (0..position)
            .filter(|start| self.lexemes[*start] == Self::MOVE)
            .find(|start| {
                let body = self.closure_body_after(*start);
                body <= position && !self.ends_between(body, position)
            })
    }

    fn closure_body_after(&self, start: usize) -> usize {
        let parameters = start + 1;
        if self.lexemes.get(parameters) != Some(&Self::PARAMETERS) {
            return parameters;
        }
        let body = parameters + 1;
        let closing = (self.lexemes[body..].iter()).position(|lexeme| *lexeme == Self::PARAMETERS);
        closing.map_or(self.lexemes.len(), |closing| body + closing + 1)
    }

    fn ends_between(&self, body: usize, position: usize) -> bool {
        let mut open_brackets = 0_usize;
        for lexeme in &self.lexemes[body..position] {
            match lexeme {
                Lexeme::Symbol('(' | '[' | '{') => open_brackets += 1,
                Lexeme::Symbol(')' | ']' | '}' | ',' | ';') if open_brackets == 0 => return true,
                Lexeme::Symbol(')' | ']' | '}') => open_brackets -= 1,
                _ => {}
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{ArgumentUse, ArgumentUses};
    use crate::core::ParsedTemplate;

    struct UseFixture;

    impl UseFixture {
        fn use_of_the_first(text: &str) -> ArgumentUse {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            ArgumentUses::of(&template).strongest(0)
        }

        fn assert_each(expected: ArgumentUse, texts: &[&str]) {
            for text in texts {
                assert_eq!(Self::use_of_the_first(text), expected, "{text}");
            }
        }
    }

    #[test]
    fn a_text_that_only_calls_or_borrows_an_argument_lends_it() {
        UseFixture::assert_each(
            ArgumentUse::Lent,
            &[
                "{0}({1})",
                "({0})()",
                "(({0}))()",
                "&{0}",
                "&mut {0}",
                "&({0})",
                "f(&{0})",
                "f({&0})",
                "{&0}",
                "f({1})",
                "\"{0}\".len()",
                "({0}(), {0}())",
                "|| {0}()",
                "vec![{0}()]",
                "{{ let value = {0}(); move || value }}",
                "{{ let early = move |x: i64, y: i64| (x, y); {0}() }}",
                "f(move || 1, {0}())",
                "(move || 1, [{0}()])",
                "for _ in 0..3 {{ {0}(); }}",
            ],
        );
    }

    #[test]
    fn a_text_that_binds_passes_or_gives_back_an_argument_takes_it() {
        UseFixture::assert_each(
            ArgumentUse::Taken,
            &[
                "{0}",
                "({0})",
                "f({0})",
                "f({1}, ({0}))",
                "f::<i64>({0})",
                "{1}.max({0})",
                "1 + f({0})",
                "vec![{0}]",
                "[{0}, {1}]",
                "({0}, 1)",
                "|| {0}",
                "Kept {{ work: {0} }}",
                "{{ let work = {0}; work() }}",
                "{{ let work: Box<dyn Fn()> = {0}; work() }}",
                "{{ f(); {0} }}",
                "{{ if {1} {{ f() }} {0} }}",
                "match {1} {{ 0 => {0}, _ => f() }}",
                "return {0}",
                "move |x: [i64; {0}]| x",
                "{{ {0}(); {0} }}",
                "({0}, {0}.work)",
            ],
        );
    }

    #[test]
    fn a_text_that_writes_an_argument_once_in_a_moving_closure_takes_it_inside() {
        UseFixture::assert_each(
            ArgumentUse::TakenInside,
            &[
                "move || {0}()",
                "move |x| f(x, {0}(x))",
                "move |x, y| {0}(x, y)",
                "move |x| {{ let y = x; {0}(y) }}",
                "Box::new(move || &{0})",
                "(1, move || [1, {0}()])",
                "async move {{ {0}() }}",
                "move || {0}({1})",
            ],
        );
    }

    #[test]
    fn a_text_that_binds_its_arguments_first_takes_one_into_a_moving_closure() {
        UseFixture::assert_each(
            ArgumentUse::Taken,
            &["move || ({0}(), {0}())", "({1}, move || {0}())"],
        );
    }

    #[test]
    fn any_other_use_of_an_argument_is_unknown() {
        UseFixture::assert_each(
            ArgumentUse::Unknown,
            &[
                "{0}.work",
                "&{0}.work",
                "{0}?",
                "match {0} {{ work => work() }}",
                "*{0}",
                "{{ let work = {0} as fn(); work() }}",
            ],
        );
    }

    #[test]
    fn a_text_that_only_clones_an_argument_clones_it() {
        UseFixture::assert_each(
            ArgumentUse::Cloned,
            &[
                "{0}.clone()",
                "({0}).clone()()",
                "move || {0}.clone()",
                "{{ {0}(); {0}.clone() }}",
            ],
        );
    }

    #[test]
    fn a_text_that_takes_an_argument_beside_another_use_of_its_own_copies_it() {
        UseFixture::assert_each(
            ArgumentUse::TakenTwice,
            &[
                "({0}, {0})",
                "({0}.clone(), {0})",
                "(move || {0}(), move || {0}())",
            ],
        );
    }
}
