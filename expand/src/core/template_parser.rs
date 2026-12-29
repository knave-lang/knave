use super::expression_operators::{BinaryOperator, OperatorToken, UnaryOperator};
use super::expression_tree::{TemplateExpression, TemplateLiteral};
use super::lexeme::Lexeme;
use super::macro_arguments::MacroArguments;
use super::template_branches::{BranchReader, BranchStarts, TemplateBranches};
use super::template_paths::{NamedValue, TemplatePaths};
use super::template_tokens::{TemplateTokens, Unsupported};

type Parsed<'t> = Result<TemplateExpression<'t>, Unsupported>;

#[derive(Clone)]
pub(super) struct TemplateParser<'l, 't> {
    tokens: TemplateTokens<'l, 't>,
}

impl<'t> TemplateParser<'_, 't> {
    const CAST: Lexeme<'static> = Lexeme::Word("as");
    const MUTABLE: Lexeme<'static> = Lexeme::Word("mut");
    const RAW: Lexeme<'static> = Lexeme::Word("raw");
    const CONSTANT: Lexeme<'static> = Lexeme::Word("const");
    const UNSAFE: Lexeme<'static> = Lexeme::Word("unsafe");
    const REFERENCE: Lexeme<'static> = Lexeme::Symbol('&');
    const MEMBER: Lexeme<'static> = Lexeme::Symbol('.');
    const SEPARATOR: Lexeme<'static> = Lexeme::Symbol(',');
    const STATEMENT_END: Lexeme<'static> = Lexeme::Symbol(';');
    const CLOSURE_PARAMETERS: Lexeme<'static> = Lexeme::Symbol('|');
    const QUALIFIED_TYPE: Lexeme<'static> = Lexeme::Symbol('<');
    const GROUP: (Lexeme<'static>, Lexeme<'static>) = (Lexeme::Symbol('('), Lexeme::Symbol(')'));
    const INDEX: (Lexeme<'static>, Lexeme<'static>) = (Lexeme::Symbol('['), Lexeme::Symbol(']'));
    const BLOCK: (Lexeme<'static>, Lexeme<'static>) = (Lexeme::Symbol('{'), Lexeme::Symbol('}'));

    pub(super) fn parse(lexemes: &'_ [Lexeme<'t>]) -> Parsed<'t> {
        let mut parser = TemplateParser {
            tokens: TemplateTokens::new(lexemes),
        };
        let expression = parser.expression()?;
        match parser.tokens.peek(0) {
            None => Ok(expression),
            Some(_) => Err(Unsupported),
        }
    }

    fn binary(&mut self, minimum: u8) -> Parsed<'t> {
        let left = self.unary()?;
        self.operations_after(left, minimum)
    }

    fn operations_after(&mut self, mut left: TemplateExpression<'t>, minimum: u8) -> Parsed<'t> {
        loop {
            if self.tokens.peek(0) == Some(Self::CAST) && BinaryOperator::CAST_PRECEDENCE >= minimum
            {
                self.tokens.advance(1);
                let target = TemplatePaths::cast_target(&mut self.tokens)?;
                left = TemplateExpression::Cast(Box::new(left), target);
                continue;
            }
            let Some((OperatorToken::Binary(operator), length)) = self.tokens.operator() else {
                return Ok(left);
            };
            if operator.precedence() < minimum {
                return Ok(left);
            }
            self.tokens.advance(length);
            let right = self.binary(operator.precedence() + 1)?;
            left = TemplateExpression::Binary(operator, Box::new(left), Box::new(right));
        }
    }

    fn assignment_after(&mut self, place: TemplateExpression<'t>) -> Parsed<'t> {
        let Some((OperatorToken::Assignment(operator), length)) = self.tokens.operator() else {
            return Ok(place);
        };
        self.tokens.advance(length);
        let value = self.expression()?;
        Ok(TemplateExpression::Assignment(
            operator,
            Box::new(place),
            Box::new(value),
        ))
    }

    fn unary(&mut self) -> Parsed<'t> {
        if self.tokens.eat(Self::REFERENCE) {
            return self.reference();
        }
        let Some(operator) = self.tokens.peek(0).and_then(UnaryOperator::of) else {
            return self.postfix();
        };
        self.tokens.advance(1);
        Ok(TemplateExpression::Unary(operator, Box::new(self.unary()?)))
    }

    fn reference(&mut self) -> Parsed<'t> {
        if self.tokens.peek(0) == Some(Self::RAW)
            && [Some(Self::CONSTANT), Some(Self::MUTABLE)].contains(&self.tokens.peek(1))
        {
            self.tokens.advance(1);
            self.tokens.eat(Self::CONSTANT);
        }
        let mutable = self.tokens.eat(Self::MUTABLE);
        let value = Box::new(self.unary()?);
        Ok(TemplateExpression::Reference { mutable, value })
    }

    fn postfix(&mut self) -> Parsed<'t> {
        let value = self.primary()?;
        self.suffixes(value)
    }

    fn suffixes(&mut self, value: TemplateExpression<'t>) -> Parsed<'t> {
        let suffixed = if self.at_member() {
            self.tokens.advance(1);
            self.member(value)
        } else if self.tokens.eat(Self::GROUP.0) {
            self.call(value)
        } else if self.tokens.eat(Self::INDEX.0) {
            self.index(value)
        } else {
            return Ok(value);
        };
        suffixed.and_then(|next| self.suffixes(next))
    }

    fn at_block_like(&self) -> bool {
        self.tokens.peek(0).is_some_and(|lexeme| {
            BranchStarts::starts(lexeme) || lexeme == Self::UNSAFE || lexeme == Self::BLOCK.0
        })
    }

    fn at_member(&self) -> bool {
        self.tokens.peek(0) == Some(Self::MEMBER) && self.tokens.peek(1) != Some(Self::MEMBER)
    }

    fn call(&mut self, callee: TemplateExpression<'t>) -> Parsed<'t> {
        let arguments = self.items(Self::GROUP.1)?;
        Ok(TemplateExpression::Call(Box::new(callee), arguments))
    }

    fn index(&mut self, value: TemplateExpression<'t>) -> Parsed<'t> {
        let index = self.expression()?;
        self.tokens.expect(Self::INDEX.1)?;
        Ok(TemplateExpression::Index(Box::new(value), Box::new(index)))
    }

    fn member(&mut self, receiver: TemplateExpression<'t>) -> Parsed<'t> {
        let member = self.tokens.peek(0).ok_or(Unsupported)?;
        self.tokens.advance(1);
        TemplatePaths::skip_turbofish(&mut self.tokens)?;
        if self.tokens.eat(Self::GROUP.0) {
            let arguments = self.items(Self::GROUP.1)?;
            return Ok(TemplateExpression::MethodCall(
                Box::new(receiver),
                arguments,
            ));
        }
        match member {
            Lexeme::Word(_) | Lexeme::Number(_) => {
                Ok(TemplateExpression::Field(Box::new(receiver)))
            }
            _ => Err(Unsupported),
        }
    }

    fn primary(&mut self) -> Parsed<'t> {
        let lexeme = self.tokens.peek(0).ok_or(Unsupported)?;
        if BranchStarts::starts(lexeme) {
            return TemplateBranches::new(self).branch();
        }
        if lexeme == Self::UNSAFE {
            self.tokens.advance(1);
            self.tokens.expect(Self::BLOCK.0)?;
            return self.block();
        }
        if matches!(lexeme, Lexeme::Word(_) | Self::QUALIFIED_TYPE) {
            return self.named();
        }
        self.tokens.advance(1);
        match Self::atom(lexeme) {
            Some(atom) => Ok(atom),
            None => self.delimited(lexeme),
        }
    }

    fn atom(lexeme: Lexeme<'t>) -> Option<TemplateExpression<'t>> {
        match lexeme {
            Lexeme::Argument(index) => Some(TemplateExpression::Placeholder(index)),
            Lexeme::Number(text) => {
                Some(TemplateExpression::Literal(TemplateLiteral::Number(text)))
            }
            Lexeme::Text => Some(TemplateExpression::Literal(TemplateLiteral::Text)),
            Lexeme::Character => Some(TemplateExpression::Literal(TemplateLiteral::Character)),
            _ => None,
        }
    }

    fn delimited(&mut self, opening: Lexeme) -> Parsed<'t> {
        match opening {
            _ if opening == Self::GROUP.0 => self.group(),
            _ if opening == Self::INDEX.0 => {
                Ok(TemplateExpression::Array(self.items(Self::INDEX.1)?))
            }
            _ if opening == Self::BLOCK.0 => self.block(),
            _ if opening == Self::CLOSURE_PARAMETERS => self.closure(),
            _ => Err(Unsupported),
        }
    }

    fn named(&mut self) -> Parsed<'t> {
        Ok(match TemplatePaths::named_value(&mut self.tokens)? {
            NamedValue::Path(segments) => TemplateExpression::Path(segments),
            NamedValue::Macro(path) => {
                let arguments = MacroArguments::of(&path, self.clone());
                self.tokens.skip_group()?;
                TemplateExpression::Macro(path, arguments)
            }
        })
    }

    fn closure(&mut self) -> Parsed<'t> {
        let mut names = Vec::new();
        while !self.tokens.eat(Self::CLOSURE_PARAMETERS) {
            if let Lexeme::Word(name) = self.tokens.peek(0).ok_or(Unsupported)? {
                names.push(name);
            }
            self.tokens.advance(1);
        }
        let body = Box::new(self.expression()?);
        Ok(TemplateExpression::Closure(names, body))
    }

    fn group(&mut self) -> Parsed<'t> {
        if self.tokens.eat(Self::GROUP.1) {
            return Ok(TemplateExpression::Tuple(Vec::new()));
        }
        let first = self.expression()?;
        if self.tokens.eat(Self::GROUP.1) {
            return Ok(TemplateExpression::Group(Box::new(first)));
        }
        self.tokens.expect(Self::SEPARATOR)?;
        let mut items = vec![first];
        items.extend(self.items(Self::GROUP.1)?);
        Ok(TemplateExpression::Tuple(items))
    }

    fn items(&mut self, close: Lexeme) -> Result<Vec<TemplateExpression<'t>>, Unsupported> {
        let mut items = Vec::new();
        while !self.tokens.eat(close) {
            items.push(self.expression()?);
            if !self.tokens.eat(Self::SEPARATOR) {
                self.tokens.expect(close)?;
                break;
            }
        }
        Ok(items)
    }
}

impl<'l, 't> BranchReader<'l, 't> for TemplateParser<'l, 't> {
    fn tokens(&mut self) -> &mut TemplateTokens<'l, 't> {
        &mut self.tokens
    }

    fn expression(&mut self) -> Parsed<'t> {
        let place = self.binary(0)?;
        self.assignment_after(place)
    }

    fn statement_expression(&mut self) -> Parsed<'t> {
        if !self.at_block_like() {
            return self.expression();
        }
        let block_like = self.primary()?;
        if !self.at_member() {
            return Ok(block_like);
        }
        let suffixed = self.suffixes(block_like)?;
        let operation = self.operations_after(suffixed, 0)?;
        self.assignment_after(operation)
    }

    fn block(&mut self) -> Parsed<'t> {
        let mut statements = Vec::new();
        while !self.tokens.eat(Self::BLOCK.1) {
            if self.tokens.eat(Self::STATEMENT_END) {
                continue;
            }
            let statement = TemplateBranches::new(self).statement()?;
            let ends_itself = BranchStarts::ends_itself(&statement);
            statements.push(statement);
            if !self.tokens.eat(Self::STATEMENT_END) && !ends_itself {
                self.tokens.expect(Self::BLOCK.1)?;
                break;
            }
        }
        Ok(TemplateExpression::Block(statements))
    }
}
