use std::collections::BTreeSet;

use super::enclosing_bodies::{EnclosingBodies, EnclosingBody};
use super::lexeme::Lexeme;
use super::placeholder_order::PlaceholderOrder;
use super::template::ParsedTemplate;
use super::template_lexemes::TemplateLexemes;
use super::written_use::WrittenUse;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgumentUse {
    Lent,
    Cloned,
    Unknown,
    Taken,
    TakenAgain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SingleUse {
    Lent,
    Cloned,
    Unknown,
    TakenAt(usize),
    TakenAgain,
}

struct PlacedUse {
    position: usize,
    used: SingleUse,
    may_run_again: bool,
}

pub struct ArgumentUses {
    uses: Vec<PlacedUse>,
    binds_arguments_first: bool,
}

impl ArgumentUses {
    pub fn of(template: &ParsedTemplate, argument: usize) -> Self {
        let lexemes = TemplateLexemes::of(template.pieces()).in_code;
        let bodies = EnclosingBodies::of(&lexemes);
        let is_borrowed = template.borrows(argument);
        let uses = (0..lexemes.len())
            .filter(|position| lexemes[*position] == Lexeme::Argument(argument))
            .map(|position| {
                let written = if is_borrowed {
                    WrittenUse::Lent
                } else {
                    WrittenUse::at(position, &lexemes)
                };
                PlacedUse::new(position, written, &bodies.innermost_first(position))
            })
            .collect();
        Self {
            uses,
            binds_arguments_first: PlaceholderOrder::of(template).repeats_or_reorders_arguments(),
        }
    }

    pub fn may_evaluate_again(&self) -> bool {
        !self.binds_arguments_first && self.uses.iter().any(|placed| placed.may_run_again)
    }

    pub fn strongest(&self) -> ArgumentUse {
        if self.include(SingleUse::TakenAgain) {
            return ArgumentUse::TakenAgain;
        }
        match self.takers().first() {
            Some(taker) if self.is_used_beside(*taker) => ArgumentUse::TakenAgain,
            Some(_) => ArgumentUse::Taken,
            None if self.include(SingleUse::Unknown) => ArgumentUse::Unknown,
            None if self.include(SingleUse::Cloned) => ArgumentUse::Cloned,
            None => ArgumentUse::Lent,
        }
    }

    fn include(&self, sought: SingleUse) -> bool {
        self.uses.iter().any(|placed| placed.used == sought)
    }

    fn takers(&self) -> BTreeSet<usize> {
        (self.uses.iter())
            .filter_map(|placed| match placed.used {
                SingleUse::TakenAt(taker) => Some(taker),
                _ => None,
            })
            .collect()
    }

    fn is_used_beside(&self, taker: usize) -> bool {
        (self.uses.iter())
            .filter(|placed| placed.used != SingleUse::TakenAt(taker))
            .any(|placed| placed.used != SingleUse::Lent || placed.position > taker)
    }
}

impl PlacedUse {
    fn new(position: usize, written: WrittenUse, bodies: &[EnclosingBody]) -> Self {
        Self {
            position,
            used: SingleUse::within(written, position, bodies),
            may_run_again: !bodies.is_empty(),
        }
    }
}

impl SingleUse {
    fn within(written: WrittenUse, position: usize, bodies: &[EnclosingBody]) -> Self {
        match written {
            WrittenUse::Discarded => Self::Lent,
            WrittenUse::Cloned => Self::Cloned,
            WrittenUse::Unknown => Self::Unknown,
            WrittenUse::Lent => (bodies.iter()).fold(Self::Lent, Self::enclosed_in),
            WrittenUse::Moved => (bodies.iter()).fold(Self::TakenAt(position), Self::enclosed_in),
        }
    }

    fn enclosed_in(self, body: &EnclosingBody) -> Self {
        match (self, body) {
            (Self::Lent, EnclosingBody::MovingClosure(start)) => Self::TakenAt(*start),
            (Self::Lent, _) => Self::Lent,
            (Self::TakenAt(_), EnclosingBody::Macro) | (Self::Unknown, _) => Self::Unknown,
            _ => Self::TakenAgain,
        }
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
            ArgumentUses::of(&template, 0).strongest()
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
                "{{ let _ = {0}; 1 }}",
                "{{ let _: Box<dyn Fn()> = {0}; 1 }}",
                "{{ _ = {0}; 1 }}",
                "move || {{ let _ = {0}; }}",
                "match {1} {{ _ => ({0})() }}",
                "!({0})()",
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
                "[{0}, {1}]",
                "({0}, 1)",
                "Kept {{ work: {0} }}",
                "{{ let work = {0}; work() }}",
                "{{ let mut work = {0}; work() }}",
                "{{ let work: Box<dyn Fn()> = {0}; work() }}",
                "{{ let mut work: Box<dyn Fn() -> [i64; 3]> = {0}; work() }}",
                "{{ let work = f([1; 2]); let next = {0}; next() }}",
                "{{ f(); {0} }}",
                "{{ if {1} {{ f() }} {0} }}",
                "Kept {{ size: 1, work: {0}, year: 2 }}",
                "return {0}",
                "return ({0})",
                "loop {{ break; }} {0}",
                "{{ {0}(); {0} }}",
                "{{ let work = &{0}; work(); {0} }}",
                "move || {0}()",
                "move |x| f(x, {0}(x))",
                "move |x| {{ let y = x; {0}(y) }}",
                "Box::new(move || &{0})",
                "(1, move || [1, {0}()])",
                "async move {{ {0}() }}",
                "move || {0}({1})",
                "move || {&0}()",
                "move || ({0}(), {0}())",
                "({1}, move || {0}())",
                "move || for _ in 0..2 {{ {0}(); }}",
            ],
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
                "{{ let ref work = {0}; work() }}",
                "{{ let Some(work) = {0}; work() }}",
                "{{ let (work, _) = {0}; work() }}",
                "{{ work = {0}; work() }}",
                "{{ {0}; 1 }}",
                "[{0}; 3]",
                "match {1} {{ 0 => {0}, _ => f() }}",
                "match ({0}) {{ work => work() }}",
                "vec![{0}]",
                "vec![f({0})]",
                "vec![move || {0}()]",
                "std::ptr::addr_of!({0}).is_null()",
                "&raw const {0}",
                "({0}.work, {0}())",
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
    fn a_text_that_takes_an_argument_beside_another_use_or_in_a_body_that_repeats_takes_it_again() {
        UseFixture::assert_each(
            ArgumentUse::TakenAgain,
            &[
                "({0}, {0})",
                "({0}.clone(), {0})",
                "(move || {0}(), move || {0}())",
                "({0}, {0}())",
                "({0}, {0}.work)",
                "(move || {0}(), {0}())",
                "|| {0}",
                "|| f({0})",
                "move || {0}",
                "move || f({0})",
                "move || move || {0}()",
                "for _ in 0..2 {{ f({0}); }}",
                "for _ in 0..2 {{ f(move || {0}()); }}",
            ],
        );
    }

    #[test]
    fn an_argument_may_be_evaluated_again_only_in_a_body_of_the_text() {
        for (text, may_evaluate_again) in [
            ("{0}()", false),
            ("{{ let work = {0}; for _ in 0..2 {{ work(); }} }}", false),
            ("move || ({0}(), {0}())", false),
            ("move || {0}()", true),
            ("|| {0}()", true),
            ("for _ in 0..2 {{ {0}(); }}", true),
            ("vec![{0}()]", true),
        ] {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let uses = ArgumentUses::of(&template, 0);
            assert_eq!(uses.may_evaluate_again(), may_evaluate_again, "{text}");
        }
    }
}
