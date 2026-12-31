use crate::core::lexeme::Lexeme;

pub(in crate::core) struct MacroCalls;

impl MacroCalls {
    const MARK: Lexeme<'static> = Lexeme::Symbol('!');
    const OPENERS: [Lexeme<'static>; 3] = [
        Lexeme::Symbol('('),
        Lexeme::Symbol('['),
        Lexeme::Symbol('{'),
    ];

    pub fn named_in<'t>(lexemes: &[Lexeme<'t>]) -> impl Iterator<Item = &'t str> {
        lexemes.windows(3).filter_map(|call| match call {
            [Lexeme::Word(name), mark, opener]
                if *mark == Self::MARK && Self::OPENERS.contains(opener) =>
            {
                Some(*name)
            }
            _ => None,
        })
    }
}
