use super::bracket_pairs::BracketPairs;
use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::match_arm::MatchArm;
use super::open_bodies::OpenBodies;
use super::piece::Piece;
use super::placeholder_body::PlaceholderBody;
use super::template_lexer::TemplateLexer;
use super::template_point::TemplatePoint;
use super::template_region::TemplateRegion;
use super::unbraced_body::UnbracedBody;

pub(super) struct PlaceholderScan<'t> {
    bodies: OpenBodies,
    after_expression_start: bool,
    trail: LexemeTrail<'t>,
    closure_parameters: bool,
}

impl<'t> PlaceholderScan<'t> {
    const CLOSURE_BAR: char = '|';
    const GENERIC_OPENER: char = '<';
    const GENERIC_CLOSER: char = '>';
    const RESULT_ARROW_START: Lexeme<'static> = Lexeme::Symbol('-');
    const RAW_NAME_MARK: Lexeme<'static> = Lexeme::Symbol('#');
    const BLOCK_CLOSER: char = '}';
    const ARROW_START_LENGTH: usize = '='.len_utf8();
    const EXPRESSION_ENDS: &'static str = ",;";

    pub fn of(pieces: &'t [Piece]) -> Vec<(usize, PlaceholderBody)> {
        let mut scan = Self {
            bodies: OpenBodies::default(),
            after_expression_start: true,
            trail: LexemeTrail::default(),
            closure_parameters: false,
        };
        let mut lexer = TemplateLexer::default();
        for (position, piece) in pieces.iter().enumerate() {
            scan.read_piece(position, piece, &mut lexer);
        }
        scan.bodies
            .into_bodies(TemplatePoint::at_start_of(pieces.len()))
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
        self.bodies.regions_mut().advance(lexeme, &self.trail, end);
        if self.ends_generics(lexeme) {
            self.bodies.regions_mut().pop();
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
                .bodies
                .regions()
                .innermost_first()
                .next()
                .is_some_and(|region| matches!(region, TemplateRegion::ClosureHead(_)));
        self.trail.follow(lexeme);
    }

    fn read_code(&mut self, lexeme: Lexeme<'t>, end: TemplatePoint) {
        match lexeme {
            Lexeme::Argument(index) => self.bodies.add_placeholder(index),
            Lexeme::Word(word) => self.read_word(word, end),
            Lexeme::Symbol(symbol) => self.read_symbol(symbol, end),
            Lexeme::Name | Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => {}
        }
    }

    fn read_word(&mut self, word: &str, end: TemplatePoint) {
        let regions = self.bodies.regions_mut();
        match word {
            "while" => regions.push(TemplateRegion::WhileCondition(UnbracedBody::new(end))),
            "for" => regions.push(TemplateRegion::ForPattern),
            "loop" => regions.push(TemplateRegion::LoopHead),
            "match" => regions.push(TemplateRegion::MatchHead),
            "if" => regions.arm().start_condition(end),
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
            self.bodies.close(symbol, start..end);
        } else if Self::EXPRESSION_ENDS.contains(symbol) && !self.closure_parameters {
            self.end_expression(start);
        } else if self.trail.ends_an_arm_arrow(Lexeme::Symbol(symbol)) {
            self.end_pattern(TemplatePoint {
                offset: start.offset - Self::ARROW_START_LENGTH,
                ..start
            });
        }
    }

    fn end_expression(&mut self, end: TemplatePoint) {
        self.bodies.end_closures(end);
        self.end_guard(end);
        self.bodies.regions_mut().arm().read_comma();
    }

    fn end_pattern(&mut self, end: TemplatePoint) {
        self.end_guard(end);
        self.bodies.regions_mut().arm().start_value();
    }

    fn end_guard(&mut self, end: TemplatePoint) {
        self.bodies.end_if(
            |region| {
                matches!(
                    region,
                    TemplateRegion::Guard { .. } | TemplateRegion::LetGuard { .. }
                )
            },
            end,
        );
    }

    fn open_generics(&mut self) {
        self.bodies
            .regions_mut()
            .pop_if(|region| region == TemplateRegion::ForPattern);
        if self.after_expression_start || self.trail.names_a_cast_type() || self.is_in_generics() {
            self.bodies.regions_mut().push(TemplateRegion::Bracket {
                closer: Self::GENERIC_CLOSER,
            });
        }
    }

    fn is_in_generics(&self) -> bool {
        self.bodies
            .regions()
            .innermost_first()
            .next()
            .is_some_and(|region| region.closes_with(Self::GENERIC_CLOSER))
    }

    fn read_bar(&mut self, end: TemplatePoint) {
        if self.bodies.regions_mut().arm().reads_a_pattern() {
            self.bodies.regions_mut().arm().read_bar(&self.trail);
        } else if self.closure_parameters {
            self.closure_parameters = false;
            self.bodies
                .regions_mut()
                .push(TemplateRegion::ClosureHead(UnbracedBody::new(end)));
        } else if self.after_expression_start {
            self.closure_parameters = true;
        }
    }

    fn open(&mut self, closer: char, start: TemplatePoint, end: TemplatePoint) {
        if closer == Self::BLOCK_CLOSER {
            self.open_block(start, end);
        } else {
            let bracket = TemplateRegion::Bracket { closer };
            self.bodies.regions_mut().push(bracket);
        }
        if self.trail.calls_a_pattern_macro() {
            let subject = TemplateRegion::Arm(MatchArm::Subject);
            self.bodies.regions_mut().push(subject);
        }
    }

    fn open_block(&mut self, block: TemplatePoint, start: TemplatePoint) {
        let closer = Self::BLOCK_CLOSER;
        let ended_head = self.end_head(block);
        let regions = self.bodies.regions_mut();
        match ended_head {
            Some(TemplateRegion::MatchHead) => {
                regions.push(TemplateRegion::Bracket { closer });
                regions.push(TemplateRegion::Arm(MatchArm::START));
            }
            None if self.trail.starts_an_async_block() => {
                regions.push(TemplateRegion::AsyncBlock { closer, start });
            }
            None | Some(TemplateRegion::BranchHead) => {
                regions.push(TemplateRegion::Bracket { closer });
            }
            Some(TemplateRegion::WhileLetValue { start: condition }) => {
                regions.push(TemplateRegion::LetLoop { start: condition });
                regions.push(TemplateRegion::DeferredBlock { closer, start });
            }
            Some(_) => regions.push(TemplateRegion::DeferredBlock { closer, start }),
        }
    }

    fn end_head(&mut self, block: TemplatePoint) -> Option<TemplateRegion> {
        if self.bodies.regions().reads_a_condition() && self.trail.ends_operand() {
            self.bodies.end_closures(block);
        }
        let trail = &self.trail;
        self.bodies
            .end_if(|region| region.is_ended_by_a_block_after(trail), block)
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
