use super::lexeme::Lexeme;
use super::piece::Piece;
use super::template_lexer::TemplateLexer;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Region {
    Bracket { closer: char, deferred: bool },
    ClosureHead,
    ClosureExpression,
    LoopHead { repeated: bool },
}

pub struct DeferredPlaceholders {
    regions: Vec<Region>,
    after_expression_start: bool,
    closure_parameters: bool,
    deferred: Vec<usize>,
}

impl DeferredPlaceholders {
    const CLOSURE_BAR: char = '|';
    const OPENERS: &'static str = "([{";
    const CLOSERS: &'static str = ")]}";
    const BLOCK_OPENER: char = '{';
    const EXPRESSION_ENDS: &'static str = ",;";
    const EXPRESSION_STARTS: &'static str = "([{,;=:>";
    const EXPRESSION_START_WORDS: [&'static str; 3] = ["move", "return", "in"];
    const REPEATED_HEAD_LOOP: &'static str = "while";
    const ONCE_HEAD_LOOPS: [&'static str; 2] = ["loop", "for"];

    pub fn may_be_in(text: &str) -> bool {
        text.contains(Self::CLOSURE_BAR)
            || text
                .split(|letter: char| !letter.is_alphanumeric())
                .any(Self::is_loop)
    }

    fn is_loop(word: &str) -> bool {
        word == Self::REPEATED_HEAD_LOOP || Self::ONCE_HEAD_LOOPS.contains(&word)
    }

    pub fn of(pieces: &[Piece]) -> Vec<usize> {
        let mut search = Self {
            regions: Vec::new(),
            after_expression_start: true,
            closure_parameters: false,
            deferred: Vec::new(),
        };
        let mut lexer = TemplateLexer::default();
        for piece in pieces {
            search.read_piece(piece, &mut lexer);
        }
        search.deferred.sort_unstable();
        search.deferred.dedup();
        search.deferred
    }

    fn read_piece(&mut self, piece: &Piece, lexer: &mut TemplateLexer) {
        match piece {
            Piece::Literal(literal) => {
                for lexeme in lexer.lex(literal) {
                    self.read(lexeme);
                }
            }
            Piece::Placeholder { index, .. } if lexer.in_code() => {
                self.read(Lexeme::Argument(*index));
            }
            Piece::Placeholder { .. }
            | Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. }
            | Piece::FormatPlaceholder { .. } => {}
        }
    }

    fn read(&mut self, lexeme: Lexeme<'_>) {
        if lexeme != Lexeme::Symbol(Self::BLOCK_OPENER) {
            self.start_closure_expression();
        }
        match lexeme {
            Lexeme::Argument(index) if self.is_deferred() => self.deferred.push(index),
            Lexeme::Word(word) => self.read_word(word),
            Lexeme::Symbol(symbol) => self.read_symbol(symbol),
            Lexeme::Argument(_) | Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => {}
        }
        self.after_expression_start = Self::starts_expression(lexeme);
    }

    fn starts_expression(lexeme: Lexeme<'_>) -> bool {
        match lexeme {
            Lexeme::Symbol(symbol) => Self::EXPRESSION_STARTS.contains(symbol),
            Lexeme::Word(word) => Self::EXPRESSION_START_WORDS.contains(&word),
            Lexeme::Argument(_) | Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => false,
        }
    }

    fn is_deferred(&self) -> bool {
        self.regions.iter().any(|region| match region {
            Region::Bracket { deferred, .. } => *deferred,
            Region::ClosureHead | Region::ClosureExpression => true,
            Region::LoopHead { repeated } => *repeated,
        })
    }

    fn read_word(&mut self, word: &str) {
        if word == Self::REPEATED_HEAD_LOOP {
            self.regions.push(Region::LoopHead { repeated: true });
        } else if Self::ONCE_HEAD_LOOPS.contains(&word) {
            self.regions.push(Region::LoopHead { repeated: false });
        }
    }

    fn read_symbol(&mut self, symbol: char) {
        if symbol == Self::CLOSURE_BAR {
            self.read_bar();
        } else if Self::OPENERS.contains(symbol) {
            self.open(symbol);
        } else if Self::CLOSERS.contains(symbol) {
            self.close(symbol);
        } else if Self::EXPRESSION_ENDS.contains(symbol) {
            self.end_closure_expressions();
        }
    }

    fn read_bar(&mut self) {
        if self.closure_parameters {
            self.closure_parameters = false;
            self.regions.push(Region::ClosureHead);
        } else if self.after_expression_start {
            self.closure_parameters = true;
        }
    }

    fn open(&mut self, opener: char) {
        let deferred = opener == Self::BLOCK_OPENER && self.ends_head_with_a_block();
        self.regions.push(Region::Bracket {
            closer: Self::closer_of(opener),
            deferred,
        });
    }

    fn ends_head_with_a_block(&mut self) -> bool {
        let ends = matches!(
            self.regions.last(),
            Some(Region::ClosureHead | Region::LoopHead { .. })
        );
        if ends {
            self.regions.pop();
        }
        ends
    }

    fn start_closure_expression(&mut self) {
        if self.regions.last() == Some(&Region::ClosureHead) {
            self.regions.pop();
            self.regions.push(Region::ClosureExpression);
        }
    }

    fn closer_of(opener: char) -> char {
        let position = Self::OPENERS.find(opener).unwrap_or_default();
        Self::CLOSERS[position..].chars().next().unwrap_or_default()
    }

    fn close(&mut self, closer: char) {
        while let Some(region) = self.regions.pop() {
            if matches!(region, Region::Bracket { closer: opened, .. } if opened == closer) {
                return;
            }
        }
    }

    fn end_closure_expressions(&mut self) {
        while self.regions.last() == Some(&Region::ClosureExpression) {
            self.regions.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DeferredPlaceholders;
    use crate::core::ParsedTemplate;

    struct DeferralFixture;

    impl DeferralFixture {
        fn deferred(text: &str) -> Vec<usize> {
            let parsed = ParsedTemplate::parse(text).expect("a template");
            DeferredPlaceholders::of(parsed.pieces())
        }
    }

    #[test]
    fn a_straight_line_template_runs_each_argument_once() {
        assert!(DeferralFixture::deferred("{0}.len() + {1}.len()").is_empty());
    }

    #[test]
    fn an_argument_in_a_closure_without_braces_is_deferred() {
        assert_eq!(DeferralFixture::deferred("{0}.unwrap_or_else(|| {1})"), [1]);
    }

    #[test]
    fn an_argument_in_a_closure_block_is_deferred() {
        assert_eq!(
            DeferralFixture::deferred("{0}.map(|item| {{ item.len() + {1} }})"),
            [1]
        );
    }

    #[test]
    fn a_comma_ends_a_closure_without_braces() {
        assert!(DeferralFixture::deferred("pair(|| 1, {0})").is_empty());
    }

    #[test]
    fn a_closure_that_takes_two_parameters_defers_its_body() {
        assert_eq!(
            DeferralFixture::deferred("{0}.fold(0, |total, (key, _)| total + key + {1})"),
            [1]
        );
    }

    #[test]
    fn a_closure_without_braces_runs_past_an_inner_block() {
        assert_eq!(
            DeferralFixture::deferred("{0}.map(|x| if x {{ {1} }} else {{ {2} }})"),
            [1, 2]
        );
    }

    #[test]
    fn a_closure_in_a_struct_field_defers_its_body() {
        assert_eq!(DeferralFixture::deferred("Holder {{ run: || {0} }}"), [0]);
    }

    #[test]
    fn a_closure_in_a_match_arm_defers_its_body() {
        assert_eq!(
            DeferralFixture::deferred("match {0} {{ _ => || {1} }}"),
            [1]
        );
    }

    #[test]
    fn a_logical_or_is_no_closure() {
        assert!(DeferralFixture::deferred("{0} || {1}").is_empty());
    }

    #[test]
    fn a_moved_closure_defers_its_body() {
        assert_eq!(DeferralFixture::deferred("spawn(move || {0})"), [0]);
    }

    #[test]
    fn a_loop_body_is_deferred() {
        assert_eq!(
            DeferralFixture::deferred(
                "{{ let mut last = {0}; loop {{ last = {1}; break; }} last }}"
            ),
            [1]
        );
    }

    #[test]
    fn a_for_loop_runs_its_iterator_once_and_its_body_repeatedly() {
        assert_eq!(
            DeferralFixture::deferred("{{ for item in {0} {{ total += {1}; }} total }}"),
            [1]
        );
    }

    #[test]
    fn a_while_loop_repeats_its_condition() {
        assert_eq!(
            DeferralFixture::deferred("{{ while {0} {{ step(); }} {1} }}"),
            [0]
        );
    }

    #[test]
    fn a_block_after_a_word_that_starts_no_loop_runs_once() {
        assert!(DeferralFixture::deferred("if {0} {{ {1} }} else {{ {2} }}").is_empty());
    }

    #[test]
    fn an_argument_after_a_loop_runs_once() {
        assert!(DeferralFixture::deferred("{{ loop {{ break; }} {0} }}").is_empty());
    }

    #[test]
    fn a_bar_inside_a_string_is_no_closure() {
        assert!(DeferralFixture::deferred("format!(\"|{{}}|\", {0})").is_empty());
    }
}
