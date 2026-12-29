use super::bracket_pairs::BracketPairs;
use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::match_arm::MatchArm;
use super::open_regions::OpenRegions;
use super::piece::Piece;
use super::placeholder_body::PlaceholderBody;
use super::scanned_placeholders::ScannedPlaceholders;
use super::template_lexer::TemplateLexer;
use super::template_point::TemplatePoint;
use super::template_region::TemplateRegion;

pub(super) struct PlaceholderScan<'t> {
    regions: OpenRegions,
    after_expression_start: bool,
    trail: LexemeTrail<'t>,
    closure_parameters: bool,
    placeholders: ScannedPlaceholders,
}

impl<'t> PlaceholderScan<'t> {
    const CLOSURE_BAR: char = '|';
    const GENERIC_OPENER: char = '<';
    const GENERIC_CLOSER: char = '>';
    const RESULT_ARROW_START: Lexeme<'static> = Lexeme::Symbol('-');
    const ARM_END: char = ',';
    const RAW_NAME_MARK: Lexeme<'static> = Lexeme::Symbol('#');
    const BLOCK_CLOSER: char = '}';
    const EXPRESSION_ENDS: &'static str = ",;";

    pub fn of(pieces: &'t [Piece]) -> Vec<(usize, PlaceholderBody)> {
        let mut scan = Self {
            regions: OpenRegions::default(),
            after_expression_start: true,
            trail: LexemeTrail::default(),
            closure_parameters: false,
            placeholders: ScannedPlaceholders::default(),
        };
        let mut lexer = TemplateLexer::default();
        for (position, piece) in pieces.iter().enumerate() {
            scan.read_piece(position, piece, &mut lexer);
        }
        scan.end_template(TemplatePoint::at_start_of(pieces.len()));
        scan.placeholders.into_bodies()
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
            _ if !lexer.in_code() => {}
            Piece::Placeholder { index, .. } => {
                self.read(
                    Lexeme::Argument(*index),
                    TemplatePoint::at_start_of(position + 1),
                );
            }
            Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. }
            | Piece::FormatPlaceholder { .. } => {
                self.read(Lexeme::Name, TemplatePoint::at_start_of(position + 1));
            }
        }
    }

    fn read(&mut self, lexeme: Lexeme<'t>, end: TemplatePoint) {
        if let Some(condition) = self.regions.advance(lexeme, &self.trail) {
            self.placeholders
                .move_before_the_loop(condition, PlaceholderBody::inside(&self.regions));
        }
        if self.ends_generics(lexeme) {
            self.regions.pop();
            self.follow(Lexeme::Name);
        } else if self.is_raw_name(lexeme) {
            self.follow(Lexeme::Name);
        } else {
            self.read_code(lexeme, end);
            self.follow(lexeme);
        }
    }

    fn ends_generics(&self, lexeme: Lexeme<'t>) -> bool {
        lexeme == Lexeme::Symbol(Self::GENERIC_CLOSER)
            && self.is_in_generics()
            && !self.trail.follows(Self::RESULT_ARROW_START)
    }

    fn is_raw_name(&self, lexeme: Lexeme<'t>) -> bool {
        matches!(lexeme, Lexeme::Word(_)) && self.trail.follows(Self::RAW_NAME_MARK)
    }

    fn follow(&mut self, lexeme: Lexeme<'t>) {
        self.after_expression_start = lexeme.starts_expression()
            || self
                .regions
                .innermost_first()
                .next()
                .is_some_and(|region| matches!(region, TemplateRegion::ClosureHead { .. }));
        self.trail.follow(lexeme);
    }

    fn read_code(&mut self, lexeme: Lexeme<'t>, end: TemplatePoint) {
        match lexeme {
            Lexeme::Argument(index) => self
                .placeholders
                .add(index, PlaceholderBody::inside(&self.regions)),
            Lexeme::Word(word) => self.read_word(word, end),
            Lexeme::Symbol(symbol) => self.read_symbol(symbol, end),
            Lexeme::Name | Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => {}
        }
    }

    fn read_word(&mut self, word: &str, end: TemplatePoint) {
        match word {
            "while" => self
                .regions
                .push(TemplateRegion::WhileCondition { start: end }),
            "for" => self.regions.push(TemplateRegion::ForPattern),
            "loop" => self.regions.push(TemplateRegion::LoopHead),
            "match" => self.regions.push(TemplateRegion::MatchHead),
            "if" => self.regions.arm().start_condition(),
            _ => {}
        }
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
        } else if let Some(closer) = BracketPairs::closer_of(symbol) {
            self.open(closer, start, end);
        } else if BracketPairs::is_closer(symbol) {
            self.close(symbol, start);
        } else if Self::EXPRESSION_ENDS.contains(symbol) && !self.closure_parameters {
            self.end_expression(symbol, start);
        } else if self.trail.ends_an_arm_arrow(Lexeme::Symbol(symbol)) {
            self.regions.arm().start_value();
        }
    }

    fn end_expression(&mut self, symbol: char, end: TemplatePoint) {
        self.end_closure_expressions(end);
        if symbol == Self::ARM_END {
            self.regions.arm().start_pattern();
        }
    }

    fn open_generics(&mut self) {
        self.regions
            .pop_if(|region| region == TemplateRegion::ForPattern);
        if self.after_expression_start || self.trail.names_a_cast_type() || self.is_in_generics() {
            self.regions.push(TemplateRegion::Bracket {
                closer: Self::GENERIC_CLOSER,
            });
        }
    }

    fn is_in_generics(&self) -> bool {
        self.regions
            .innermost_first()
            .next()
            .is_some_and(|region| region.closes_with(Self::GENERIC_CLOSER))
    }

    fn read_bar(&mut self, end: TemplatePoint) {
        if self.regions.arm().reads_a_pattern() {
            self.regions.arm().read_bar(&self.trail);
        } else if self.closure_parameters {
            self.closure_parameters = false;
            self.regions
                .push(TemplateRegion::ClosureHead { start: end });
        } else if self.after_expression_start {
            self.closure_parameters = true;
        }
    }

    fn open(&mut self, closer: char, start: TemplatePoint, end: TemplatePoint) {
        if closer == Self::BLOCK_CLOSER {
            self.open_block(start, end);
        } else {
            self.regions.push(TemplateRegion::Bracket { closer });
        }
        if self.trail.calls_a_pattern_macro() {
            self.regions.push(TemplateRegion::Arm(MatchArm::Subject));
        }
    }

    fn open_block(&mut self, block: TemplatePoint, start: TemplatePoint) {
        let closer = Self::BLOCK_CLOSER;
        match self.end_head(block) {
            Some(TemplateRegion::MatchHead) => {
                self.regions.push(TemplateRegion::Bracket { closer });
                self.regions.push(TemplateRegion::Arm(MatchArm::START));
            }
            None if self.trail.starts_an_async_block() => {
                self.regions
                    .push(TemplateRegion::AsyncBlock { closer, start });
            }
            None | Some(TemplateRegion::BranchHead) => {
                self.regions.push(TemplateRegion::Bracket { closer });
            }
            Some(_) => self
                .regions
                .push(TemplateRegion::DeferredBlock { closer, start }),
        }
    }

    fn end_head(&mut self, block: TemplatePoint) -> Option<TemplateRegion> {
        if self.regions.reads_a_condition() && self.trail.ends_operand() {
            self.end_closure_expressions(block);
        }
        let head = self
            .regions
            .pop_if(|region| region.is_ended_by_a_block_after(&self.trail))?;
        self.end_region(head, block);
        Some(head)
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
        while let Some(region) = self.regions.pop_if(TemplateRegion::is_closure_expression) {
            self.end_region(region, end);
        }
    }

    fn end_template(&mut self, end: TemplatePoint) {
        while let Some(region) = self.regions.pop() {
            self.end_region(region, end);
        }
        self.placeholders
            .end_bodies_from(TemplatePoint::default(), end);
    }

    fn end_region(&mut self, region: TemplateRegion, end: TemplatePoint) {
        if let Some(start) = region.unbraced_start() {
            self.placeholders.end_bodies_from(start, end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PlaceholderScan;
    use crate::core::template_point::TemplatePoint;
    use crate::core::{ParsedTemplate, Piece};

    struct HeadFixture;

    impl HeadFixture {
        const HEADS: [&str; 6] = [
            "for step in",
            "while",
            "while let Some(step) =",
            "while ready && let Some(step) =",
            "while let Some(row) = next && let Row {{ step }} =",
            "while if ready {{ 1 }} else {{ 2 }} ==",
        ];

        const OPERAND_ENDS: [&str; 30] = [
            "steps",
            "self",
            "r#match",
            "row.r#in",
            "10",
            "2.5",
            "2.",
            "\"text\"",
            "'c'",
            "next()",
            "row[0]",
            "vec!{{ 1 }}",
            "unsafe {{ next() }}",
            "next()?",
            "next().await",
            "make::<u8>",
            "make::<Vec<u8>>",
            "row as Steps<u8>",
            "row as *const Steps<u8>",
            "row as *const *mut step::Steps<u8>",
            "row as &'a Steps<u8, u8>",
            "row as &&Steps<u8>",
            "0..",
            "..",
            "break",
            "{1}",
            "{&1}",
            "{!name}",
            "{T}",
            "{name T}",
        ];

        const OPERAND_STARTS: [&str; 23] = [
            "",
            "!",
            "-",
            "*",
            "&",
            "&mut",
            "&raw const",
            "steps ==",
            "steps <",
            "steps >",
            "steps >>",
            "row as usize >",
            "row as usize * width >",
            "row as usize & mask >",
            "steps +",
            "steps |",
            "ready &&",
            "ready ||",
            "unsafe",
            "async move",
            "return",
            "match step {{ 0 => 1, _ => 2 }} +",
            "'step:",
        ];

        fn finds_the_body(head: &str) -> bool {
            let text = format!("{head} {{{{ {{0}}");
            let parsed = ParsedTemplate::parse(&text).expect("a template");
            let argument = PlaceholderScan::of(parsed.pieces())
                .into_iter()
                .find(|(index, _)| *index == 0);
            argument.map(|(_, body)| body.start) == Some(Self::end_of_last_block(parsed.pieces()))
        }

        fn end_of_last_block(pieces: &[Piece]) -> TemplatePoint {
            let argument = pieces.len() - 1;
            let Some(Piece::Literal(literal)) = pieces.get(argument - 1) else {
                panic!("the body opens in a literal");
            };
            TemplatePoint {
                piece: argument - 1,
                offset: literal.trim_end().len(),
            }
        }
    }

    #[test]
    fn a_block_after_a_whole_operand_is_the_body_of_the_loop() {
        for head in HeadFixture::HEADS {
            for operand in HeadFixture::OPERAND_ENDS {
                let head = format!("{head} {operand}");
                assert!(HeadFixture::finds_the_body(&head), "{head}");
            }
        }
    }

    #[test]
    fn a_block_where_an_operand_starts_belongs_to_the_head() {
        for head in HeadFixture::HEADS {
            for operand in HeadFixture::OPERAND_STARTS {
                let head = format!("{head} {operand} {{{{ step }}}}");
                assert!(HeadFixture::finds_the_body(&head), "{head}");
            }
        }
    }

    #[test]
    fn a_branch_in_a_head_leaves_the_body_to_the_loop() {
        for branch in [
            "if {{ ready }} {{ 1 }} else {{ 2 }}",
            "if ready {{ 1 }} else if done {{ 2 }} else {{ 3 }}",
            "if let Row {{ step }} = row {{ step }} else {{ 0 }}",
            "match {{ step }} {{ 0 => 1, _ => 2 }}",
            "|step| step",
            "|step| if step {{ 1 }} else {{ 2 }}",
            "|step| {{ step }}",
        ] {
            for head in HeadFixture::HEADS {
                let head = format!("{head} {branch}");
                assert!(HeadFixture::finds_the_body(&head), "{head}");
            }
        }
    }
}
