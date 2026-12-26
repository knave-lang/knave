use super::lexeme::Lexeme;
use super::piece::Piece;
use super::placeholder_body::PlaceholderBody;
use super::template_lexer::TemplateLexer;
use super::template_point::TemplatePoint;
use super::template_region::TemplateRegion;

pub(super) struct PlaceholderScan<'t> {
    regions: Vec<TemplateRegion>,
    after_expression_start: bool,
    previous: Option<Lexeme<'t>>,
    closure_parameters: bool,
    placeholders: Vec<(usize, PlaceholderBody)>,
}

impl<'t> PlaceholderScan<'t> {
    const CLOSURE_BAR: char = '|';
    const GENERIC_OPENER: char = '<';
    const GENERIC_CLOSER: char = '>';
    const RESULT_ARROW_START: Lexeme<'static> = Lexeme::Symbol('-');
    const OPENERS: &'static str = "([{";
    const CLOSERS: &'static str = ")]}";
    const BLOCK_OPENER: char = '{';
    const EXPRESSION_ENDS: &'static str = ",;";

    pub fn of(pieces: &'t [Piece]) -> Vec<(usize, PlaceholderBody)> {
        let mut scan = Self {
            regions: Vec::new(),
            after_expression_start: true,
            previous: None,
            closure_parameters: false,
            placeholders: Vec::new(),
        };
        let mut lexer = TemplateLexer::default();
        for (position, piece) in pieces.iter().enumerate() {
            scan.read_piece(position, piece, &mut lexer);
        }
        scan.end_template(TemplatePoint::at_start_of(pieces.len()));
        scan.placeholders
    }

    fn read_piece(&mut self, position: usize, piece: &'t Piece, lexer: &mut TemplateLexer) {
        match piece {
            Piece::Literal(literal) => {
                for (lexeme, offset) in lexer.lex_with_ends(literal) {
                    let end = TemplatePoint {
                        piece: position,
                        offset,
                    };
                    self.read(lexeme, end);
                }
            }
            Piece::Placeholder { index, .. } if lexer.in_code() => {
                self.read(
                    Lexeme::Argument(*index),
                    TemplatePoint::at_start_of(position + 1),
                );
            }
            Piece::Placeholder { .. }
            | Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. }
            | Piece::FormatPlaceholder { .. } => {}
        }
    }

    fn read(&mut self, lexeme: Lexeme<'t>, end: TemplatePoint) {
        if let Some(region) = self.regions.last_mut() {
            *region = region.before(lexeme);
        }
        match lexeme {
            Lexeme::Argument(index) => self.placeholders.push((index, self.body())),
            Lexeme::Word(word) => self.read_word(word, end),
            Lexeme::Symbol(symbol) => self.read_symbol(symbol, end),
            Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => {}
        }
        self.after_expression_start = lexeme.starts_expression() || self.ends_closure_head();
        self.previous = Some(lexeme);
    }

    fn body(&self) -> PlaceholderBody {
        let mut assigns_again = false;
        for region in self.regions.iter().rev() {
            if let Some(start) = region.body_start() {
                return PlaceholderBody {
                    start,
                    unbraced_end: None,
                    assigns_again,
                };
            }
            assigns_again |= *region == TemplateRegion::WhileLetValue;
        }
        PlaceholderBody {
            start: TemplatePoint::default(),
            unbraced_end: None,
            assigns_again,
        }
    }

    fn ends_closure_head(&self) -> bool {
        matches!(
            self.regions.last(),
            Some(TemplateRegion::ClosureHead { .. })
        )
    }

    fn read_word(&mut self, word: &str, end: TemplatePoint) {
        let head = match word {
            "while" => TemplateRegion::WhileCondition { start: end },
            "for" => TemplateRegion::ForPattern,
            "loop" => TemplateRegion::LoopHead,
            "if" | "match" if self.reads_a_condition() => TemplateRegion::BranchHead,
            _ => return,
        };
        self.regions.push(head);
    }

    fn reads_a_condition(&self) -> bool {
        self.regions
            .last()
            .is_some_and(|region| region.reads_a_condition())
    }

    fn read_symbol(&mut self, symbol: char, end: TemplatePoint) {
        let start = TemplatePoint {
            offset: end.offset - symbol.len_utf8(),
            ..end
        };
        if symbol == Self::CLOSURE_BAR {
            self.read_bar(end);
        } else if symbol == Self::GENERIC_OPENER {
            self.open_generics();
        } else if symbol == Self::GENERIC_CLOSER {
            self.close_generics();
        } else if Self::OPENERS.contains(symbol) {
            self.open(symbol, start, end);
        } else if Self::CLOSERS.contains(symbol) {
            self.close(symbol, start);
        } else if Self::EXPRESSION_ENDS.contains(symbol) && !self.closure_parameters {
            self.end_closure_expressions(start);
        }
    }

    fn open_generics(&mut self) {
        let binds_lifetimes = self
            .regions
            .pop_if(|region| *region == TemplateRegion::ForPattern)
            .is_some();
        if binds_lifetimes || self.after_expression_start || self.is_in_generics() {
            self.regions.push(TemplateRegion::Bracket {
                closer: Self::GENERIC_CLOSER,
            });
        }
    }

    fn close_generics(&mut self) {
        if self.is_in_generics() && self.previous != Some(Self::RESULT_ARROW_START) {
            self.regions.pop();
        }
    }

    fn is_in_generics(&self) -> bool {
        self.regions
            .last()
            .is_some_and(|region| region.closes_with(Self::GENERIC_CLOSER))
    }

    fn read_bar(&mut self, end: TemplatePoint) {
        if self.closure_parameters {
            self.closure_parameters = false;
            self.regions
                .push(TemplateRegion::ClosureHead { start: end });
        } else if self.after_expression_start {
            self.closure_parameters = true;
        }
    }

    fn open(&mut self, opener: char, start: TemplatePoint, end: TemplatePoint) {
        let closer = Self::closer_of(opener);
        let region = if opener == Self::BLOCK_OPENER && self.leaves_head(start) {
            TemplateRegion::DeferredBlock { closer, start: end }
        } else {
            TemplateRegion::Bracket { closer }
        };
        self.regions.push(region);
    }

    fn leaves_head(&mut self, block: TemplatePoint) -> bool {
        let previous = self.previous;
        let head = self
            .regions
            .pop_if(|region| region.is_ended_by_a_block_after(previous));
        if let Some(head) = head {
            self.end_region(head, block);
        }
        head.is_some_and(|head| head != TemplateRegion::BranchHead)
    }

    fn closer_of(opener: char) -> char {
        let position = Self::OPENERS.find(opener).unwrap_or_default();
        Self::CLOSERS[position..].chars().next().unwrap_or_default()
    }

    fn close(&mut self, closer: char, end: TemplatePoint) {
        while let Some(region) = self.regions.pop() {
            if region.closes_with(closer) {
                return;
            }
            self.end_region(region, end);
        }
    }

    fn end_closure_expressions(&mut self, end: TemplatePoint) {
        while let Some(region) = self
            .regions
            .pop_if(|region| matches!(region, TemplateRegion::ClosureExpression { .. }))
        {
            self.end_region(region, end);
        }
    }

    fn end_template(&mut self, end: TemplatePoint) {
        while let Some(region) = self.regions.pop() {
            self.end_region(region, end);
        }
        self.end_bodies_from(TemplatePoint::default(), end);
    }

    fn end_region(&mut self, region: TemplateRegion, end: TemplatePoint) {
        if let Some(start) = region.unbraced_start() {
            self.end_bodies_from(start, end);
        }
    }

    fn end_bodies_from(&mut self, start: TemplatePoint, end: TemplatePoint) {
        for (_, body) in &mut self.placeholders {
            if body.start == start {
                body.unbraced_end = Some(end);
            }
        }
    }
}
