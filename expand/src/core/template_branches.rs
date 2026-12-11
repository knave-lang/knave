use super::expression_tree::TemplateExpression;
use super::lexeme::Lexeme;
use super::template_tokens::{TemplateTokens, Unsupported};

type Parsed<'t> = Result<TemplateExpression<'t>, Unsupported>;

pub(super) trait BranchReader<'l, 't: 'l> {
    fn tokens(&mut self) -> &mut TemplateTokens<'l, 't>;
    fn expression(&mut self) -> Parsed<'t>;
    fn block(&mut self) -> Parsed<'t>;
}

pub(super) struct BranchStarts;

impl BranchStarts {
    const IF: Lexeme<'static> = Lexeme::Word("if");
    const MATCH: Lexeme<'static> = Lexeme::Word("match");

    pub(super) fn starts(lexeme: Lexeme) -> bool {
        lexeme == Self::IF || lexeme == Self::MATCH
    }

    pub(super) fn ends_itself(statement: &TemplateExpression) -> bool {
        matches!(
            statement,
            TemplateExpression::Block(_)
                | TemplateExpression::If(..)
                | TemplateExpression::Match(..)
        )
    }
}

pub(super) struct TemplateBranches<'p, R> {
    parser: &'p mut R,
}

impl<'p, 'l, 't: 'l, R: BranchReader<'l, 't>> TemplateBranches<'p, R> {
    const IF: Lexeme<'static> = BranchStarts::IF;
    const ELSE: Lexeme<'static> = Lexeme::Word("else");
    const MATCH: Lexeme<'static> = BranchStarts::MATCH;
    const LET: Lexeme<'static> = Lexeme::Word("let");
    const BINDING_REFERENCE: Lexeme<'static> = Lexeme::Word("ref");
    const MUTABLE: Lexeme<'static> = Lexeme::Word("mut");
    const NEGATION: Lexeme<'static> = Lexeme::Symbol('-');
    const ASSIGNMENT: Lexeme<'static> = Lexeme::Symbol('=');
    const ARM_ARROW: [Lexeme<'static>; 2] = [Lexeme::Symbol('='), Lexeme::Symbol('>')];
    const SEPARATOR: Lexeme<'static> = Lexeme::Symbol(',');
    const BLOCK: (Lexeme<'static>, Lexeme<'static>) = (Lexeme::Symbol('{'), Lexeme::Symbol('}'));

    pub(super) fn new(parser: &'p mut R) -> Self {
        Self { parser }
    }

    pub(super) fn branch(mut self) -> Parsed<'t> {
        if self.parser.tokens().eat(Self::IF) {
            return self.if_expression();
        }
        self.parser.tokens().expect(Self::MATCH)?;
        self.match_expression()
    }

    pub(super) fn statement(mut self) -> Parsed<'t> {
        if !self.parser.tokens().eat(Self::LET) {
            return self.parser.expression();
        }
        self.pattern()?;
        self.parser.tokens().expect(Self::ASSIGNMENT)?;
        Ok(TemplateExpression::Let(Box::new(self.parser.expression()?)))
    }

    fn if_expression(&mut self) -> Parsed<'t> {
        let condition = self.parser.expression()?;
        let then = self.block()?;
        let otherwise = if !self.parser.tokens().eat(Self::ELSE) {
            None
        } else if self.parser.tokens().eat(Self::IF) {
            Some(Box::new(self.if_expression()?))
        } else {
            Some(Box::new(self.block()?))
        };
        Ok(TemplateExpression::If(
            Box::new(condition),
            Box::new(then),
            otherwise,
        ))
    }

    fn block(&mut self) -> Parsed<'t> {
        self.parser.tokens().expect(Self::BLOCK.0)?;
        self.parser.block()
    }

    fn match_expression(&mut self) -> Parsed<'t> {
        let scrutinee = self.parser.expression()?;
        self.parser.tokens().expect(Self::BLOCK.0)?;
        let mut arms = Vec::new();
        while !self.parser.tokens().eat(Self::BLOCK.1) && self.arm(&mut arms)? {}
        Ok(TemplateExpression::Match(Box::new(scrutinee), arms))
    }

    fn arm(&mut self, arms: &mut Vec<TemplateExpression<'t>>) -> Result<bool, Unsupported> {
        arms.extend(self.guard()?);
        let body = self.parser.expression()?;
        let ends_itself = BranchStarts::ends_itself(&body);
        arms.push(body);
        if self.parser.tokens().eat(Self::SEPARATOR) || ends_itself {
            return Ok(true);
        }
        self.parser.tokens().expect(Self::BLOCK.1)?;
        Ok(false)
    }

    fn guard(&mut self) -> Result<Option<TemplateExpression<'t>>, Unsupported> {
        self.pattern()?;
        let guard = if self.parser.tokens().eat(Self::IF) {
            Some(self.parser.expression()?)
        } else {
            None
        };
        for lexeme in Self::ARM_ARROW {
            self.parser.tokens().expect(lexeme)?;
        }
        Ok(guard)
    }

    fn pattern(&mut self) -> Result<(), Unsupported> {
        let tokens = self.parser.tokens();
        tokens.eat(Self::BINDING_REFERENCE);
        tokens.eat(Self::MUTABLE);
        let negated = tokens.eat(Self::NEGATION);
        match tokens.peek(0) {
            Some(Lexeme::Number(_)) => {}
            Some(Lexeme::Word(_) | Lexeme::Text | Lexeme::Character) if !negated => {}
            _ => return Err(Unsupported),
        }
        tokens.advance(1);
        Ok(())
    }
}
