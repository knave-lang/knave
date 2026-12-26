use super::expression_tree::TemplateExpression;
use super::lexeme::Lexeme;
use super::template_tokens::{TemplateTokens, Unsupported};

type Parsed<'t> = Result<TemplateExpression<'t>, Unsupported>;

pub(super) trait BranchReader<'l, 't: 'l> {
    fn tokens(&mut self) -> &mut TemplateTokens<'l, 't>;
    fn expression(&mut self) -> Parsed<'t>;
    fn statement_expression(&mut self) -> Parsed<'t>;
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

#[derive(Default)]
struct MatchArms<'t> {
    expressions: Vec<TemplateExpression<'t>>,
    binding: Binding,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Binding {
    #[default]
    Nothing,
    Reference,
    Value,
    MutableReference,
}

impl Binding {
    fn bound<'t>(self, value: TemplateExpression<'t>) -> TemplateExpression<'t> {
        match self {
            Self::Nothing | Self::Value => value,
            Self::Reference | Self::MutableReference => TemplateExpression::Reference {
                mutable: self == Self::MutableReference,
                value: Box::new(value),
            },
        }
    }
}

impl<'p, 'l, 't: 'l, R: BranchReader<'l, 't>> TemplateBranches<'p, R> {
    const IF: Lexeme<'static> = BranchStarts::IF;
    const ELSE: Lexeme<'static> = Lexeme::Word("else");
    const MATCH: Lexeme<'static> = BranchStarts::MATCH;
    const LET: Lexeme<'static> = Lexeme::Word("let");
    const WILDCARD: Lexeme<'static> = Lexeme::Word("_");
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
            return self.parser.statement_expression();
        }
        let is_ignored = self.parser.tokens().peek(0) == Some(Self::WILDCARD);
        let binding = self.pattern()?;
        self.parser.tokens().expect(Self::ASSIGNMENT)?;
        let value = Box::new(binding.bound(self.parser.expression()?));
        Ok(if is_ignored {
            TemplateExpression::Ignored(value)
        } else {
            TemplateExpression::Let(value)
        })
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
        let mut arms = MatchArms::default();
        while !self.parser.tokens().eat(Self::BLOCK.1) && self.arm(&mut arms)? {}
        Ok(TemplateExpression::Match(
            Box::new(arms.binding.bound(scrutinee)),
            arms.expressions,
        ))
    }

    fn arm(&mut self, arms: &mut MatchArms<'t>) -> Result<bool, Unsupported> {
        arms.binding = arms.binding.max(self.pattern()?);
        arms.expressions.extend(self.guard()?);
        let body = self.parser.statement_expression()?;
        let ends_itself = BranchStarts::ends_itself(&body);
        arms.expressions.push(body);
        if self.parser.tokens().eat(Self::SEPARATOR) || ends_itself {
            return Ok(true);
        }
        self.parser.tokens().expect(Self::BLOCK.1)?;
        Ok(false)
    }

    fn guard(&mut self) -> Result<Option<TemplateExpression<'t>>, Unsupported> {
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

    fn pattern(&mut self) -> Result<Binding, Unsupported> {
        let tokens = self.parser.tokens();
        if tokens.eat(Self::BINDING_REFERENCE) {
            let binding = if tokens.eat(Self::MUTABLE) {
                Binding::MutableReference
            } else {
                Binding::Reference
            };
            return self.name().map(|_| binding);
        }
        if tokens.eat(Self::MUTABLE) {
            return self.name();
        }
        if tokens.eat(Self::NEGATION) {
            return self.number();
        }
        match tokens.peek(0) {
            Some(Lexeme::Word(_)) => self.name(),
            Some(Lexeme::Text | Lexeme::Character) => {
                tokens.advance(1);
                Ok(Binding::Nothing)
            }
            _ => self.number(),
        }
    }

    fn name(&mut self) -> Result<Binding, Unsupported> {
        let tokens = self.parser.tokens();
        let binding = match tokens.peek(0) {
            Some(Self::WILDCARD) => Binding::Nothing,
            Some(Lexeme::Word(_)) => Binding::Value,
            _ => return Err(Unsupported),
        };
        tokens.advance(1);
        Ok(binding)
    }

    fn number(&mut self) -> Result<Binding, Unsupported> {
        let tokens = self.parser.tokens();
        let Some(Lexeme::Number(_)) = tokens.peek(0) else {
            return Err(Unsupported);
        };
        tokens.advance(1);
        Ok(Binding::Nothing)
    }
}
