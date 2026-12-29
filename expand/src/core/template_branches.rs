use super::expression_tree::{TemplateArm, TemplateExpression};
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
    arms: Vec<TemplateArm<'t>>,
    binding: Binding,
}

struct Pattern<'t> {
    name: Option<&'t str>,
    binding: Binding,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Binding {
    #[default]
    Plain,
    MutableReference,
}

impl Binding {
    fn or(self, other: Self) -> Self {
        if self == Self::MutableReference {
            self
        } else {
            other
        }
    }

    fn bound<'t>(self, value: TemplateExpression<'t>) -> TemplateExpression<'t> {
        match self {
            Self::Plain => value,
            Self::MutableReference => TemplateExpression::Reference {
                mutable: true,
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
        let pattern = self.pattern()?;
        self.parser.tokens().expect(Self::ASSIGNMENT)?;
        let value = self.parser.expression()?;
        let bound = pattern.binding.bound(value);
        Ok(TemplateExpression::Let(pattern.name, Box::new(bound)))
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
            arms.arms,
        ))
    }

    fn arm(&mut self, arms: &mut MatchArms<'t>) -> Result<bool, Unsupported> {
        let pattern = self.pattern()?;
        arms.binding = arms.binding.or(pattern.binding);
        let guard = self.guard()?;
        let body = self.parser.statement_expression()?;
        let ends_itself = BranchStarts::ends_itself(&body);
        arms.arms.push(TemplateArm {
            name: pattern.name,
            guard,
            body,
        });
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

    fn binding(&mut self) -> Binding {
        let tokens = self.parser.tokens();
        if tokens.eat(Self::BINDING_REFERENCE) && tokens.eat(Self::MUTABLE) {
            return Binding::MutableReference;
        }
        tokens.eat(Self::MUTABLE);
        Binding::Plain
    }

    fn pattern(&mut self) -> Result<Pattern<'t>, Unsupported> {
        let binding = self.binding();
        let tokens = self.parser.tokens();
        let negated = tokens.eat(Self::NEGATION);
        let name = match tokens.peek(0) {
            Some(Lexeme::Number(_)) => None,
            Some(Lexeme::Text | Lexeme::Character) if !negated => None,
            Some(Lexeme::Word(word)) if !negated => Self::bound_name(word),
            _ => return Err(Unsupported),
        };
        tokens.advance(1);
        Ok(Pattern { name, binding })
    }

    fn bound_name(word: &str) -> Option<&str> {
        let binds =
            !Lexeme::is_a_whole_operand_keyword(word) && !word.starts_with(char::is_uppercase);
        binds.then_some(word)
    }
}
