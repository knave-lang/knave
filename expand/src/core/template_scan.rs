use super::evaluated_paths::EvaluatedPaths;
use super::lexeme::Lexeme;
use super::lexeme_context::LexemeContext;
use super::region::Region;
use super::region_ending::RegionEnding;
use super::region_form::{Exit, Head, RegionForm};
use super::region_opening::RegionOpening;
use super::region_stack::RegionStack;

pub(super) struct TemplateScan<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    stack: RegionStack<'t>,
    after_expression_start: bool,
    closure_parameters: bool,
    deferred: Vec<usize>,
    skipped_before_a_later_argument: Vec<usize>,
}

pub(super) struct TemplatePlaces {
    pub deferred: Vec<usize>,
    pub paths: EvaluatedPaths,
    pub skipped_before_a_later_argument: Vec<usize>,
}

impl<'l, 't> TemplateScan<'l, 't> {
    const CLOSURE_BAR: char = '|';
    const LOGICAL_OPERATORS: &'static str = "&|";
    const OPENERS: &'static str = "([{";
    const CLOSERS: &'static str = ")]}";
    const BLOCK_OPENER: Lexeme<'static> = Lexeme::Symbol('{');
    const ARGUMENT_END: char = ',';
    const STATEMENT_END: char = ';';
    const ARROW_START: Lexeme<'static> = Lexeme::Symbol('=');
    const ARROW_END: char = '>';
    const EXPRESSION_STARTS: &'static str = "([{,;=:>";
    const EXPRESSION_START_WORDS: [&'static str; 3] = ["move", "return", "in"];
    const RETURN: &'static str = "return";
    const BREAK: &'static str = "break";
    const CONTINUE: &'static str = "continue";
    const ELSE: Lexeme<'static> = Lexeme::Word("else");

    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            stack: RegionStack::new(),
            after_expression_start: true,
            closure_parameters: false,
            deferred: Vec::new(),
            skipped_before_a_later_argument: Vec::new(),
        }
    }

    pub fn places(mut self) -> TemplatePlaces {
        for (position, lexeme) in self.lexemes.iter().enumerate() {
            self.read(*lexeme, LexemeContext::new(self.lexemes, position));
        }
        TemplatePlaces {
            deferred: self.deferred,
            paths: self.stack.into_paths(),
            skipped_before_a_later_argument: self.skipped_before_a_later_argument,
        }
    }

    fn read(&mut self, lexeme: Lexeme<'t>, context: LexemeContext<'l, 't>) {
        if lexeme != Self::BLOCK_OPENER {
            self.start_closure_expression();
        }
        match lexeme {
            Lexeme::Argument(argument) => self.place(argument),
            Lexeme::Word(word) => self.read_word(word, context),
            Lexeme::Symbol(symbol) => self.read_symbol(symbol, context),
            Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => {}
        }
        self.after_expression_start = Self::starts_expression(lexeme);
    }

    fn start_closure_expression(&mut self) {
        if let Some((region, _)) = self.stack.last()
            && region.form == RegionForm::ClosureHead
        {
            region.form = RegionForm::ClosureExpression;
        }
    }

    fn starts_expression(lexeme: Lexeme<'_>) -> bool {
        match lexeme {
            Lexeme::Symbol(symbol) => Self::EXPRESSION_STARTS.contains(symbol),
            Lexeme::Word(word) => Self::EXPRESSION_START_WORDS.contains(&word),
            Lexeme::Argument(_) | Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => false,
        }
    }

    fn place(&mut self, argument: usize) {
        let paths = self.stack.paths();
        let skipped = (0..argument).filter(|earlier| !paths.always_evaluate(*earlier));
        self.skipped_before_a_later_argument.extend(skipped);
        paths.evaluate(argument);
        let deferring = self.stack.innermost(|region| region.form.defers());
        self.deferred.extend(deferring.map(|_| argument));
    }

    fn read_word(&mut self, word: &str, context: LexemeContext<'l, 't>) {
        if word == Self::RETURN {
            self.stack
                .start(Region::of(RegionForm::Exit(Exit::Nowhere)));
        } else if word == Self::BREAK {
            self.start_exit(context, Exit::EndOf);
        } else if word == Self::CONTINUE {
            self.start_exit(context, |_| Exit::Nowhere);
        } else if let Some(head) = Head::named(word) {
            self.start_head(head, context);
        }
    }

    fn start_exit(&mut self, context: LexemeContext<'l, 't>, exit_to: impl Fn(usize) -> Exit) {
        let target = self.stack.innermost(|region| match context.target_label() {
            Some(label) => region.label == Some(label),
            None => region.form.is_a_loop(),
        });
        let exit = target.map_or(Exit::OutsideTheText, exit_to);
        self.stack.start(Region::of(RegionForm::Exit(exit)));
    }

    fn start_head(&mut self, head: Head, context: LexemeContext<'l, 't>) {
        let last = self.stack.last().map(|(region, _)| region.form);
        match (last, head) {
            (Some(RegionForm::Pattern), Head::If)
            | (Some(RegionForm::Head(Head::Else)), Head::Else) => {}
            (Some(RegionForm::Head(Head::Else)), Head::If) => self.turn_else_into_if(),
            _ => self.push_head(head, context),
        }
    }

    fn turn_else_into_if(&mut self) {
        if let Some((region, _)) = self.stack.last() {
            region.form = RegionForm::Head(Head::If);
        }
    }

    fn push_head(&mut self, head: Head, context: LexemeContext<'l, 't>) {
        let mut region = Region::of(RegionForm::Head(head));
        region.label = context.own_label();
        if head == Head::Else {
            region.paths.end(self.stack.paths().clone());
        }
        self.stack.start(region);
    }

    fn read_symbol(&mut self, symbol: char, context: LexemeContext<'l, 't>) {
        if let Some(position) = Self::OPENERS.find(symbol) {
            let closer = Self::CLOSERS[position..].chars().next().unwrap_or_default();
            RegionOpening::new(&mut self.stack, context).open(symbol, closer);
        } else if Self::LOGICAL_OPERATORS.contains(symbol) {
            self.read_operator(symbol, context);
        } else {
            self.read_end(symbol, context);
        }
    }

    fn read_operator(&mut self, symbol: char, context: LexemeContext<'l, 't>) {
        if symbol == Self::CLOSURE_BAR && (self.closure_parameters || self.after_expression_start) {
            self.read_bar();
        } else if context.is_before(Lexeme::Symbol(symbol)) && !context.is_at_an_operand() {
            self.stack.start(Region::of(RegionForm::RightSide));
        }
    }

    fn read_bar(&mut self) {
        if self.closure_parameters {
            self.stack.start(Region::of(RegionForm::ClosureHead));
        }
        self.closure_parameters = !self.closure_parameters;
    }

    fn read_end(&mut self, symbol: char, context: LexemeContext<'l, 't>) {
        let mut ending = RegionEnding::new(&mut self.stack);
        match symbol {
            Self::ARGUMENT_END => ending.end_argument(),
            Self::STATEMENT_END => ending.end_statement(),
            Self::ARROW_END if context.before().last() == Some(&Self::ARROW_START) => {
                ending.start_arm();
            }
            _ if !Self::CLOSERS.contains(symbol) => {}
            _ if context.is_before(Self::ELSE) => ending.close_before_an_else(symbol),
            _ => ending.close(symbol),
        }
    }
}
