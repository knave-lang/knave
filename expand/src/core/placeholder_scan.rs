use super::bracket_pairs::BracketPairs;
use super::leading_block::LeadingBlock;
use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::match_arm::MatchArm;
use super::open_bodies::OpenBodies;
use super::open_generics::OpenGenerics;
use super::piece::Piece;
use super::placeholder_body::PlaceholderBody;
use super::template_lexer::TemplateLexer;
use super::template_point::TemplatePoint;
use super::template_region::TemplateRegion;
use super::unbraced_body::UnbracedBody;

pub(super) struct PlaceholderScan<'t> {
    bodies: OpenBodies,
    trail: LexemeTrail<'t>,
    joining_bar_end: Option<TemplatePoint>,
}

impl<'t> PlaceholderScan<'t> {
    const CLOSURE_BAR: char = '|';
    const GENERIC_OPENER: char = '<';
    const RAW_NAME_MARK: Lexeme<'static> = Lexeme::Symbol('#');
    const BLOCK_CLOSER: char = '}';
    const ARM_ARROW_START: char = '=';
    const ARM_ARROW_END: char = '>';
    const PATTERN_WORDS: [Lexeme<'static>; 2] = [Lexeme::Word("let"), Lexeme::Word("for")];
    const STATEMENT_END: Lexeme<'static> = Lexeme::Symbol(';');
    const PATTERN_MACROS: [Lexeme<'static>; 3] = [
        Lexeme::Word("matches"),
        Lexeme::Word("assert_matches"),
        Lexeme::Word("debug_assert_matches"),
    ];
    const EXPRESSION_ENDS: &'static str = ",;";

    pub fn of(pieces: &'t [Piece]) -> Vec<(usize, PlaceholderBody)> {
        let mut scan = Self {
            bodies: OpenBodies::default(),
            trail: LexemeTrail::default(),
            joining_bar_end: None,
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
        self.end_statement_before(lexeme);
        self.bodies.regions_mut().advance(lexeme, &self.trail, end);
        if self.generics().are_ended_by(lexeme) {
            self.bodies.regions_mut().pop_if(|_| true);
            self.trail.follow(Lexeme::Name);
        } else if self.is_raw_name(lexeme) {
            self.trail.follow(Lexeme::Name);
        } else {
            self.read_code(lexeme, end);
            self.trail.follow(lexeme);
        }
    }

    fn end_statement_before(&mut self, lexeme: Lexeme<'t>) {
        let statement = self.bodies.regions_mut().statement();
        if let Some(statement) = statement
            && statement.ends_before(lexeme, &self.trail)
        {
            *statement = LeadingBlock::STATEMENT_START;
            self.trail.follow(Self::STATEMENT_END);
        }
    }

    fn generics(&mut self) -> OpenGenerics<'_, 't> {
        OpenGenerics::new(self.bodies.regions_mut(), &self.trail)
    }

    fn is_raw_name(&self, lexeme: Lexeme<'t>) -> bool {
        matches!(lexeme, Lexeme::Word(_)) && self.trail.follows(Self::RAW_NAME_MARK)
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
            "for"
                if regions
                    .statement()
                    .is_some_and(|statement| statement.is_an_item()) => {}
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
            self.read_bar(start, end);
        } else if symbol == Self::GENERIC_OPENER {
            self.generics().open();
        } else if let Some(closer) = BracketPairs::closer_of(symbol) {
            self.open(closer, start, end);
        } else if BracketPairs::is_closer(symbol) {
            self.bodies.close(symbol, start..end);
        } else if Self::EXPRESSION_ENDS.contains(symbol) {
            self.end_expression(start);
        } else if self.ends_an_arm_arrow(symbol) {
            self.end_pattern(TemplatePoint {
                offset: start.offset - Self::ARM_ARROW_START.len_utf8(),
                ..start
            });
        }
    }

    fn ends_an_arm_arrow(&self, symbol: char) -> bool {
        symbol == Self::ARM_ARROW_END && self.trail.follows(Lexeme::Symbol(Self::ARM_ARROW_START))
    }

    fn end_expression(&mut self, end: TemplatePoint) {
        self.bodies.end_closures(end);
        self.end_guard(end);
        self.bodies.regions_mut().arm().read_comma();
        if let Some(statement) = self.bodies.regions_mut().statement() {
            *statement = LeadingBlock::STATEMENT_START;
        }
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

    fn read_bar(&mut self, start: TemplatePoint, end: TemplatePoint) {
        let regions = self.bodies.regions_mut();
        if regions.arm().reads_a_pattern() {
            regions.arm().read_bar(&self.trail);
        } else if regions
            .pop_if(|region| region == TemplateRegion::ClosureParameters)
            .is_some()
        {
            regions.push(TemplateRegion::ClosureHead(UnbracedBody::new(end)));
        } else if self.trail.ends_operand() {
            self.joining_bar_end = Some(end);
        } else if self.starts_a_closure(start) {
            self.bodies
                .regions_mut()
                .push(TemplateRegion::ClosureParameters);
        }
    }

    fn starts_a_closure(&self, bar: TemplatePoint) -> bool {
        self.joining_bar_end != Some(bar) && !self.expects_a_pattern()
    }

    fn expects_a_pattern(&self) -> bool {
        Self::PATTERN_WORDS
            .into_iter()
            .any(|word| self.trail.follows(word))
    }

    fn open(&mut self, closer: char, start: TemplatePoint, end: TemplatePoint) {
        let called_macro = self.trail.called_macro();
        if closer == Self::BLOCK_CLOSER && called_macro.is_none() {
            self.open_block(start, end);
        } else {
            let bracket = TemplateRegion::Bracket { closer };
            self.bodies.regions_mut().push(bracket);
        }
        if called_macro.is_some_and(|name| Self::PATTERN_MACROS.contains(&name)) {
            let subject = TemplateRegion::Arm(MatchArm::Subject);
            self.bodies.regions_mut().push(subject);
        }
    }

    fn open_block(&mut self, block: TemplatePoint, start: TemplatePoint) {
        let ended_head = self.end_head(block);
        let region = self.block_after(ended_head, start);
        let regions = self.bodies.regions_mut();
        if let Some(TemplateRegion::WhileLetValue { start }) = ended_head {
            regions.push(TemplateRegion::LetLoop { start });
        }
        regions.push(region);
        regions.push(match ended_head {
            Some(TemplateRegion::MatchHead) => TemplateRegion::Arm(MatchArm::START),
            _ => TemplateRegion::Statement(LeadingBlock::STATEMENT_START),
        });
    }

    fn block_after(
        &self,
        ended_head: Option<TemplateRegion>,
        start: TemplatePoint,
    ) -> TemplateRegion {
        let closer = Self::BLOCK_CLOSER;
        match ended_head {
            None if self.trail.starts_an_async_block() => {
                TemplateRegion::AsyncBlock { closer, start }
            }
            None | Some(TemplateRegion::BranchHead | TemplateRegion::MatchHead) => {
                TemplateRegion::Bracket { closer }
            }
            Some(_) => TemplateRegion::DeferredBlock { closer, start },
        }
    }

    fn end_head(&mut self, block: TemplatePoint) -> Option<TemplateRegion> {
        if self.bodies.regions().reads_a_condition() && self.trail.ends_a_head() {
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
    use crate::core::owners_fixture::OwnersFixture;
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

        const OPERAND_ENDS: [&str; 33] = [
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
            "break 'steps",
            "continue",
            "continue 'steps",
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

    #[test]
    fn a_bar_where_an_operand_starts_begins_a_closure() {
        for before in [
            "",
            "f(",
            "f(a, ",
            "f(&",
            "f(&mut ",
            "f(async ",
            "f(move ",
            "f(async move ",
            "f(static ",
            "break ",
            "break 'steps ",
            "return ",
            "a = ",
            "a == ",
            "a && ",
            "a || ",
            "|b| ",
            "|| ",
            "match a { 0 => ",
        ] {
            let before = before.replace('{', "{{");
            assert_eq!(
                OwnersFixture::with_owner(&format!("loop {{{{ {before}|n| n + {{0}}; }}}}")),
                format!("loop {{{{ {before}|n| {{{{ let owner; n + {{0}} }}}}; }}}}")
            );
        }
    }

    #[test]
    fn a_bar_that_joins_operands_or_patterns_begins_no_closure() {
        for text in [
            "a | b | {0}",
            "a || b || {0}",
            "self | b | {0}",
            "true || false || {0}",
            "a.await | b | {0}",
            "let | A | B = {0}",
            "let A | B = {0}",
            "if let | A | B = {0} {{ }}",
            "for | A | B in {0} {{ }}",
        ] {
            assert_eq!(
                OwnersFixture::with_owner(&format!("loop {{{{ {text}; }}}}")),
                format!("loop {{{{ let owner; {text}; }}}}")
            );
        }
    }

    #[test]
    fn the_parameters_of_a_closure_end_at_a_bar_outside_their_brackets() {
        for parameters in [
            "",
            "(Ok(n) | Err(n))",
            "(0 | 1 | _, n)",
            "[a | b, ..]",
            "Row { step: 0 | 1, .. }",
            "n: Pair<u8, u8>, (a | b)",
            "n: [u8; 2]",
        ] {
            let parameters = parameters.replace('{', "{{").replace('}', "}}");
            for (body, owned) in [
                ("n + {0}", "{{ let owner; n + {0} }}"),
                ("{{ n + {0} }}", "{{ let owner; n + {0} }}"),
            ] {
                assert_eq!(
                    OwnersFixture::with_owner(&format!(
                        "loop {{{{ f(|{parameters}| {body}, 1); }}}}"
                    )),
                    format!("loop {{{{ f(|{parameters}| {owned}, 1); }}}}")
                );
            }
        }
    }

    #[test]
    fn a_comma_between_the_generics_of_a_qualified_type_keeps_a_closure_open() {
        for before in ["", "n * ", "n << ", "!"] {
            assert_eq!(
                OwnersFixture::with_owner(&format!(
                    "f(|n| {before}<A as B<u8, u8>>::C + {{0}}, 1)"
                )),
                format!("f(|n| {{{{ let owner; {before}<A as B<u8, u8>>::C + {{0}} }}}}, 1)")
            );
        }
    }

    #[test]
    fn a_shift_opens_no_generics() {
        assert_eq!(
            OwnersFixture::with_owner("f(|n| n << {0}, |m| m)"),
            "f(|n| {{ let owner; n << {0} }}, |m| m)"
        );
    }
}
