use super::expression_tree::TemplateExpression;
use super::lexeme::Lexeme;
use super::template_branches::BranchReader;
use super::template_tokens::Unsupported;

pub(super) enum TemplateItems<'t> {
    Listed(Vec<TemplateExpression<'t>>),
    Repeated {
        item: TemplateExpression<'t>,
        count: TemplateExpression<'t>,
    },
}

impl<'t> TemplateItems<'t> {
    const SEPARATOR: Lexeme<'static> = Lexeme::Symbol(',');
    const REPETITION: Lexeme<'static> = Lexeme::Symbol(';');

    pub(super) fn read<'l>(
        reader: &mut impl BranchReader<'l, 't>,
        close: Lexeme,
    ) -> Result<Self, Unsupported>
    where
        't: 'l,
    {
        if reader.tokens().eat(close) {
            return Ok(Self::Listed(Vec::new()));
        }
        let item = reader.expression()?;
        if reader.tokens().eat(Self::REPETITION) {
            return Self::repeated(reader, item, close);
        }
        Self::listed_after(reader, item, close)
    }

    fn repeated<'l>(
        reader: &mut impl BranchReader<'l, 't>,
        item: TemplateExpression<'t>,
        close: Lexeme,
    ) -> Result<Self, Unsupported>
    where
        't: 'l,
    {
        let count = reader.expression()?;
        reader.tokens().expect(close)?;
        Ok(Self::Repeated { item, count })
    }

    fn listed_after<'l>(
        reader: &mut impl BranchReader<'l, 't>,
        first: TemplateExpression<'t>,
        close: Lexeme,
    ) -> Result<Self, Unsupported>
    where
        't: 'l,
    {
        let mut items = vec![first];
        if reader.tokens().eat(Self::SEPARATOR) {
            items.extend(Self::listed(reader, close)?);
        } else {
            reader.tokens().expect(close)?;
        }
        Ok(Self::Listed(items))
    }

    pub(super) fn listed<'l>(
        reader: &mut impl BranchReader<'l, 't>,
        close: Lexeme,
    ) -> Result<Vec<TemplateExpression<'t>>, Unsupported>
    where
        't: 'l,
    {
        let mut items = Vec::new();
        while !reader.tokens().eat(close) {
            items.push(reader.expression()?);
            if !reader.tokens().eat(Self::SEPARATOR) {
                reader.tokens().expect(close)?;
                break;
            }
        }
        Ok(items)
    }

    pub(super) fn grouped<'l>(
        reader: &mut impl BranchReader<'l, 't>,
        close: Lexeme,
    ) -> Result<TemplateExpression<'t>, Unsupported>
    where
        't: 'l,
    {
        if reader.tokens().eat(close) {
            return Ok(TemplateExpression::Tuple(Vec::new()));
        }
        let first = reader.expression()?;
        if reader.tokens().eat(close) {
            return Ok(TemplateExpression::Group(Box::new(first)));
        }
        reader.tokens().expect(Self::SEPARATOR)?;
        let mut items = vec![first];
        items.extend(Self::listed(reader, close)?);
        Ok(TemplateExpression::Tuple(items))
    }

    pub(super) fn into_array(self) -> TemplateExpression<'t> {
        match self {
            Self::Listed(items) => TemplateExpression::Array(items),
            Self::Repeated { item, count } => {
                TemplateExpression::Repeat(Box::new(item), Box::new(count))
            }
        }
    }

    pub(super) fn into_arguments(self) -> Vec<TemplateExpression<'t>> {
        match self {
            Self::Listed(items) => items,
            Self::Repeated { item, count } => vec![item, count],
        }
    }
}
