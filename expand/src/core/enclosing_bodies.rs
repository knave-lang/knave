use super::lexeme::Lexeme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EnclosingBody {
    MovingClosure(usize),
    Repeating,
    Macro,
}

struct ClosureBody {
    start: usize,
    body: usize,
    owner: EnclosingBody,
}

pub(super) struct EnclosingBodies<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    closures: Vec<ClosureBody>,
}

impl<'l, 't> EnclosingBodies<'l, 't> {
    const MOVE: Lexeme<'static> = Lexeme::Word("move");
    const BAR: Lexeme<'static> = Lexeme::Symbol('|');
    const BANG: Lexeme<'static> = Lexeme::Symbol('!');
    const GENERICS_START: Lexeme<'static> = Lexeme::Symbol('<');
    const BLOCK_START: char = '{';
    const REPEATED_HEAD_LOOPS: [&'static str; 2] = ["while", "loop"];
    const ONCE_HEAD_LOOP: &'static str = "for";
    const WORDS_BEFORE_A_VALUE: [&'static str; 9] = [
        "break", "else", "if", "in", "match", "move", "mut", "return", "while",
    ];
    const WORDS_AFTER_A_BLOCK_IN_A_HEAD: [&'static str; 2] = ["as", "else"];

    pub fn of(lexemes: &'l [Lexeme<'t>]) -> Self {
        let mut bodies = Self {
            lexemes,
            closures: Vec::new(),
        };
        let mut position = 0;
        while position < lexemes.len() {
            position = bodies.read_closure_at(position);
        }
        bodies
    }

    pub fn precedes_a_value(lexeme: Option<&Lexeme<'_>>) -> bool {
        match lexeme {
            None => true,
            Some(Lexeme::Symbol(symbol)) => !matches!(symbol, ')' | ']' | '?'),
            Some(Lexeme::Word(word)) => Self::WORDS_BEFORE_A_VALUE.contains(word),
            Some(_) => false,
        }
    }

    pub fn innermost_first(&self, position: usize) -> Vec<EnclosingBody> {
        (0..position)
            .rev()
            .filter_map(|start| self.body_from(start, position))
            .collect()
    }

    fn read_closure_at(&mut self, position: usize) -> usize {
        let after = position + 1;
        match self.lexemes[position] {
            Self::MOVE if self.lexemes.get(after) != Some(&Self::BAR) => {
                self.add_closure(position, after, EnclosingBody::MovingClosure(position));
                after
            }
            Self::BAR if Self::precedes_a_value(self.before(position)) => {
                self.read_parameters(position)
            }
            Self::BAR if self.lexemes.get(after) == Some(&Self::BAR) => after + 1,
            _ => after,
        }
    }

    fn read_parameters(&mut self, opening: usize) -> usize {
        let parameters = opening + 1;
        let closing = (self.lexemes[parameters..].iter()).position(|lexeme| *lexeme == Self::BAR);
        let body = closing.map_or(self.lexemes.len(), |closing| parameters + closing + 1);
        if self.before(opening) == Some(&Self::MOVE) {
            let start = opening - 1;
            self.add_closure(start, body, EnclosingBody::MovingClosure(start));
        } else {
            self.add_closure(opening, body, EnclosingBody::Repeating);
        }
        body
    }

    fn add_closure(&mut self, start: usize, body: usize, owner: EnclosingBody) {
        self.closures.push(ClosureBody { start, body, owner });
    }

    fn before(&self, position: usize) -> Option<&Lexeme<'t>> {
        self.lexemes[..position].last()
    }

    fn body_from(&self, start: usize, position: usize) -> Option<EnclosingBody> {
        if self.is_in_a_loop_from(start, position) {
            return Some(EnclosingBody::Repeating);
        }
        if self.is_in_a_macro_from(start, position) {
            return Some(EnclosingBody::Macro);
        }
        (self.closures.iter())
            .find(|closure| closure.start == start)
            .filter(|closure| closure.body <= position)
            .filter(|closure| self.open_brackets(closure.body, position).is_some())
            .map(|closure| closure.owner)
    }

    fn is_in_a_macro_from(&self, start: usize, position: usize) -> bool {
        let is_named = matches!(self.before(start), Some(Lexeme::Word(_)))
            && !Self::precedes_a_value(self.before(start));
        is_named
            && self.lexemes[start] == Self::BANG
            && (self.open_brackets(start + 1, position)).is_some_and(|open| !open.is_empty())
    }

    fn is_in_a_loop_from(&self, start: usize, position: usize) -> bool {
        let Lexeme::Word(word) = self.lexemes[start] else {
            return false;
        };
        let head = start + 1;
        if word == Self::ONCE_HEAD_LOOP {
            self.lexemes.get(head) != Some(&Self::GENERICS_START)
                && (self.open_in_a_loop(head, position))
                    .is_some_and(|open| open.first() == Some(&Self::BLOCK_START))
        } else {
            Self::REPEATED_HEAD_LOOPS.contains(&word)
                && self.open_in_a_loop(head, position).is_some()
        }
    }

    fn open_in_a_loop(&self, head: usize, position: usize) -> Option<Vec<char>> {
        let has_ended = (head..position).any(|closing| {
            self.lexemes[closing] == Lexeme::Symbol('}')
                && self.starts_a_statement(closing + 1)
                && (self.open_brackets(head, closing + 1)).is_some_and(|open| open.is_empty())
        });
        if has_ended {
            return None;
        }
        self.open_brackets(head, position)
    }

    fn starts_a_statement(&self, position: usize) -> bool {
        match self.lexemes.get(position) {
            Some(Lexeme::Word(word)) => !Self::WORDS_AFTER_A_BLOCK_IN_A_HEAD.contains(word),
            Some(Lexeme::Argument(_) | Lexeme::Symbol('(' | '[')) => true,
            _ => false,
        }
    }

    fn open_brackets(&self, body: usize, position: usize) -> Option<Vec<char>> {
        let mut open = Vec::new();
        for lexeme in &self.lexemes[body..position] {
            match lexeme {
                Lexeme::Symbol(opening @ ('(' | '[' | '{')) => open.push(*opening),
                Lexeme::Symbol(')' | ']' | '}') => {
                    open.pop()?;
                }
                Lexeme::Symbol(',' | ';') if open.is_empty() => return None,
                _ => {}
            }
        }
        Some(open)
    }
}

#[cfg(test)]
mod tests {
    use super::{EnclosingBodies, EnclosingBody};
    use crate::core::ParsedTemplate;
    use crate::core::lexeme::Lexeme;
    use crate::core::template_lexemes::TemplateLexemes;

    struct BodyFixture;

    impl BodyFixture {
        fn around_the_argument(text: &str) -> Vec<EnclosingBody> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let lexemes = TemplateLexemes::of(template.pieces()).in_code;
            let position = (lexemes.iter())
                .position(|lexeme| *lexeme == Lexeme::Argument(0))
                .expect("an argument");
            EnclosingBodies::of(&lexemes).innermost_first(position)
        }

        fn assert_each(expected: &[EnclosingBody], texts: &[&str]) {
            for text in texts {
                assert_eq!(Self::around_the_argument(text), expected, "{text}");
            }
        }
    }

    #[test]
    fn no_body_is_around_an_argument_that_runs_once() {
        BodyFixture::assert_each(
            &[],
            &[
                "{0}()",
                "f(|| 1, {0}())",
                "f(move || 1, {0}())",
                "f(|x| x, |y| y, {0})",
                "{1} | {0}()",
                "{1} || {0}()",
                "{1}? | {0}()",
                "[1] | {0}()",
                "f(1) | {0}()",
                "!{0}()",
                "return !({0}())",
                "|x: [i64; {0}]| x",
                "move |x: [i64; {0}]| x",
                "for item in {0}() {{ f(item); }}",
                "for item in f({0}) {{ f(item); }}",
                "{{ let work: Box<dyn for<'a> Fn(&'a str)> = {0}; work }}",
                "{{ for item in {1} {{ f(item); }} {0} }}",
                "{{ for item in {1} {{ f(item); }} let work = {0}; work }}",
                "{{ while f() {{ g(); }} ({0})() }}",
                "{{ while f() {{ g(); }} [{0}] }}",
                "{{ loop {{ break; }}; {0} }}",
                "{{ println!(\"{{}}\", 1); {0} }}",
            ],
        );
    }

    #[test]
    fn a_closure_without_move_and_a_loop_repeat_their_bodies() {
        BodyFixture::assert_each(
            &[EnclosingBody::Repeating],
            &[
                "|| {0}()",
                "|x| {0}(x)",
                "f(&|x| {0}(x))",
                "f(&mut |x| {0}(x))",
                "f(1, |x| [x, {0}(x)])",
                "{1} || (|| {0}())()",
                "for item in {1} {{ {0}(item); }}",
                "while {0}() {{ f(); }}",
                "while f() {{ {0}(); }}",
                "while {{ f() }} {{ {0}(); }}",
                "while {{ f() }} && {0}() {{ g(); }}",
                "while if f() {{ g() }} else {{ h() }} {{ {0}(); }}",
                "loop {{ break {0}(); }}",
            ],
        );
    }

    #[test]
    fn a_moving_closure_is_told_by_where_it_starts() {
        BodyFixture::assert_each(
            &[EnclosingBody::MovingClosure(0)],
            &[
                "move || {0}()",
                "move |x| {0}(x)",
                "move |x| x | {0}(x)",
                "move {{ {0}() }}",
            ],
        );
        BodyFixture::assert_each(
            &[EnclosingBody::MovingClosure(1)],
            &["async move {{ {0}() }}"],
        );
    }

    #[test]
    fn an_argument_of_a_macro_is_in_the_macro() {
        BodyFixture::assert_each(
            &[EnclosingBody::Macro],
            &["vec![{0}]", "f!({0})", "{{ f! {{ {0} }} }}", "vec![f({0})]"],
        );
    }

    #[test]
    fn the_innermost_body_comes_first() {
        BodyFixture::assert_each(
            &[EnclosingBody::Repeating, EnclosingBody::MovingClosure(0)],
            &["move || |x| {0}(x)", "move || for _ in f() {{ {0}(); }}"],
        );
        BodyFixture::assert_each(
            &[EnclosingBody::MovingClosure(2), EnclosingBody::Repeating],
            &["|| move || {0}()"],
        );
    }
}
