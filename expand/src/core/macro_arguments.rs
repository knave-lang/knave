use super::expression_tree::TemplateExpression;
use super::lexeme::Lexeme;
use super::standard_macro::StandardMacro;
use super::template_branches::BranchReader;
use super::template_tokens::Unsupported;

pub(super) struct MacroArguments;

impl MacroArguments {
    const EVALUATING_EACH: [&'static str; 8] = [
        "eprint", "eprintln", "format", "print", "println", "vec", "write", "writeln",
    ];
    const DELIMITERS: [(Lexeme<'static>, Lexeme<'static>); 3] = [
        (Lexeme::Symbol('('), Lexeme::Symbol(')')),
        (Lexeme::Symbol('['), Lexeme::Symbol(']')),
        (Lexeme::Symbol('{'), Lexeme::Symbol('}')),
    ];
    const SEPARATOR: Lexeme<'static> = Lexeme::Symbol(',');

    pub(super) fn of<'l, 't: 'l>(
        path: &[&str],
        mut reader: impl BranchReader<'l, 't>,
    ) -> Result<Vec<TemplateExpression<'t>>, Unsupported> {
        if Self::evaluates_each(path) {
            Self::read(&mut reader)
        } else {
            Ok(Vec::new())
        }
    }

    pub(super) fn evaluates_each(path: &[&str]) -> bool {
        StandardMacro::named_by(path).is_some_and(|name| Self::EVALUATING_EACH.contains(&name))
    }

    fn read<'l, 't: 'l>(
        reader: &mut impl BranchReader<'l, 't>,
    ) -> Result<Vec<TemplateExpression<'t>>, Unsupported> {
        let close = Self::closing(reader)?;
        let mut arguments = Vec::new();
        while !reader.tokens().eat(close) {
            arguments.push(reader.expression()?);
            if !reader.tokens().eat(Self::SEPARATOR) {
                reader.tokens().expect(close)?;
                break;
            }
        }
        Ok(arguments)
    }

    fn closing<'l, 't: 'l>(
        reader: &mut impl BranchReader<'l, 't>,
    ) -> Result<Lexeme<'static>, Unsupported> {
        Self::DELIMITERS
            .into_iter()
            .find_map(|(open, close)| reader.tokens().eat(open).then_some(close))
            .ok_or(Unsupported)
    }
}
