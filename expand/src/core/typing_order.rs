use super::lexeme::Lexeme;
use super::piece::Piece;
use super::template::ParsedTemplate;
use super::template_lexer::TemplateLexer;

pub struct TypingOrder<'c> {
    is_closure: &'c dyn Fn(usize) -> bool,
    groups: Vec<Group>,
    follows_a_callee: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum GroupKind {
    #[default]
    Sequence,
    Parentheses,
    Call,
}

#[derive(Default)]
struct Group {
    kind: GroupKind,
    values: Vec<usize>,
    closures: Vec<usize>,
    item: Item,
}

#[derive(Default)]
struct Item {
    positions: Vec<usize>,
    lexemes: usize,
    bars: usize,
}

impl<'c> TypingOrder<'c> {
    const PARENTHESIS: char = '(';
    const OPENERS: &'static str = "([{";
    const CLOSERS: &'static str = ")]}";
    const CALLEE_ENDS: &'static str = ")>";
    const SEPARATOR: char = ',';

    pub fn of(template: &ParsedTemplate, is_closure: &'c dyn Fn(usize) -> bool) -> Vec<usize> {
        let mut order = Self {
            is_closure,
            groups: vec![Group::default()],
            follows_a_callee: false,
        };
        let mut lexer = TemplateLexer::default();
        for piece in template.pieces() {
            order.read_piece(piece, &mut lexer);
        }
        while order.groups.len() > 1 {
            order.close();
        }
        Self::without_repeats(order.finished_group())
    }

    fn read_piece(&mut self, piece: &Piece, lexer: &mut TemplateLexer) {
        match piece {
            Piece::Literal(literal) => {
                for lexeme in lexer.lex(literal) {
                    self.read(lexeme);
                }
            }
            Piece::Placeholder { index, .. } => self.read(Lexeme::Argument(*index)),
            Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. }
            | Piece::FormatPlaceholder { .. } => {}
        }
    }

    fn read(&mut self, lexeme: Lexeme<'_>) {
        match lexeme {
            Lexeme::Symbol(symbol) if Self::OPENERS.contains(symbol) => self.open(symbol),
            Lexeme::Symbol(symbol) if Self::CLOSERS.contains(symbol) => self.close(),
            Lexeme::Symbol(Self::SEPARATOR) if !self.group().item.is_in_parameters() => {
                self.finish_item();
            }
            other => self.group().item.read(other),
        }
        self.follows_a_callee = match lexeme {
            Lexeme::Word(_) | Lexeme::Argument(_) => true,
            Lexeme::Symbol(symbol) => Self::CALLEE_ENDS.contains(symbol),
            _ => false,
        };
    }

    fn open(&mut self, opener: char) {
        let kind = match opener {
            Self::PARENTHESIS if self.follows_a_callee => GroupKind::Call,
            Self::PARENTHESIS => GroupKind::Parentheses,
            _ => GroupKind::Sequence,
        };
        self.groups.push(Group {
            kind,
            ..Group::default()
        });
    }

    fn close(&mut self) {
        if self.groups.len() > 1 {
            let kind = self.group().kind;
            let positions = self.finished_group();
            self.groups.pop();
            self.group().item.hold(kind, positions);
        }
    }

    fn finished_group(&mut self) -> Vec<usize> {
        self.finish_item();
        let group = std::mem::take(self.group());
        [group.values, group.closures].concat()
    }

    fn finish_item(&mut self) {
        let is_closure = self.is_closure;
        let group = self.group();
        let item = std::mem::take(&mut group.item);
        if group.kind == GroupKind::Call && item.is_closure(is_closure) {
            group.closures.extend(item.positions);
        } else {
            group.values.extend(item.positions);
        }
    }

    fn group(&mut self) -> &mut Group {
        (self.groups.last_mut()).expect("the outermost group stays open")
    }

    fn without_repeats(positions: Vec<usize>) -> Vec<usize> {
        let mut first = Vec::new();
        for position in positions {
            if !first.contains(&position) {
                first.push(position);
            }
        }
        first
    }
}

impl Item {
    const BAR: Lexeme<'static> = Lexeme::Symbol('|');
    const LEXEMES_OF_BRACKETS: usize = 2;
    const MOVE: Lexeme<'static> = Lexeme::Word("move");

    fn read(&mut self, lexeme: Lexeme<'_>) {
        if lexeme == Self::MOVE {
            return;
        }
        let starts_or_ends_parameters =
            lexeme == Self::BAR && (self.lexemes == 0 || self.is_in_parameters());
        self.bars += usize::from(starts_or_ends_parameters);
        self.lexemes += 1;
        if let Lexeme::Argument(position) = lexeme {
            self.positions.push(position);
        }
    }

    fn hold(&mut self, kind: GroupKind, positions: Vec<usize>) {
        self.lexemes += match kind {
            GroupKind::Parentheses => positions.len(),
            GroupKind::Sequence | GroupKind::Call => Self::LEXEMES_OF_BRACKETS,
        };
        self.positions.extend(positions);
    }

    fn is_in_parameters(&self) -> bool {
        self.bars == 1
    }

    fn is_closure(&self, is_closure: impl Fn(usize) -> bool) -> bool {
        let is_one_placeholder = self.lexemes == 1 && self.positions.len() == 1;
        self.bars > 0 || (is_one_placeholder && is_closure(self.positions[0]))
    }
}

#[cfg(test)]
mod tests {
    use super::TypingOrder;
    use crate::core::ParsedTemplate;

    struct OrderFixture;

    impl OrderFixture {
        const CLOSURE: usize = 0;

        fn order(text: &str) -> Vec<usize> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            TypingOrder::of(&template, &|position| position == Self::CLOSURE)
        }
    }

    #[test]
    fn a_closure_among_the_arguments_of_a_call_comes_after_the_other_arguments() {
        for text in ["run({0}, {1})", "{1}.fold({0}, 1)", "run({1}, {0})"] {
            assert_eq!(OrderFixture::order(text), [1, 0], "{text}");
        }
    }

    #[test]
    fn a_closure_that_the_template_writes_comes_after_the_other_arguments() {
        assert_eq!(OrderFixture::order("run(|| {1}, {2})"), [2, 1]);
    }

    #[test]
    fn a_closure_waits_only_for_the_arguments_of_its_own_call() {
        assert_eq!(OrderFixture::order("(run({0}, {1}), {2})"), [1, 0, 2]);
    }

    #[test]
    fn a_closure_outside_the_arguments_of_a_call_keeps_its_place() {
        for text in ["({0}, {1}).1", "[{0}, {1}]", "vec![{0}, {1}]"] {
            assert_eq!(OrderFixture::order(text), [0, 1], "{text}");
        }
    }

    #[test]
    fn a_repeated_placeholder_counts_where_it_first_stands() {
        assert_eq!(OrderFixture::order("({1}, {2}, {1})"), [1, 2]);
    }

    #[test]
    fn a_closure_with_several_parameters_is_one_argument() {
        assert_eq!(
            OrderFixture::order("{1}.fold(1, move |total, item| total + {2}).max({3}, {4})"),
            [1, 2, 3, 4]
        );
        assert_eq!(OrderFixture::order("fold(move |a, b| {1}, {2})"), [2, 1]);
    }

    #[test]
    fn a_logical_or_is_no_closure() {
        assert_eq!(OrderFixture::order("run({1} || {2}, {3})"), [1, 2, 3]);
    }

    #[test]
    fn a_closure_that_an_operator_reads_keeps_its_place() {
        for text in ["run(&{0}, {1})", "run([{0}], {1})", "run(f({0}), {1})"] {
            assert_eq!(OrderFixture::order(text), [0, 1], "{text}");
        }
    }

    #[test]
    fn a_closure_in_parentheses_is_a_closure() {
        assert_eq!(OrderFixture::order("run(({0}), {1})"), [1, 0]);
    }

    #[test]
    fn a_called_closure_keeps_its_place() {
        assert_eq!(OrderFixture::order("{0}({1}) + {2}"), [0, 1, 2]);
    }

    #[test]
    fn a_macro_inside_a_larger_expression_keeps_a_closure_in_its_place() {
        assert_eq!(OrderFixture::order("vec![({0}, {1})].len()"), [0, 1]);
        assert_eq!(OrderFixture::order("pair!({0}, {1})"), [0, 1]);
    }

    #[test]
    fn a_method_with_written_types_is_a_call() {
        assert_eq!(OrderFixture::order("{1}.map::<u8, _>({0}, {2})"), [1, 2, 0]);
        assert_eq!(OrderFixture::order("make()({0}, {1})"), [1, 0]);
    }
}
