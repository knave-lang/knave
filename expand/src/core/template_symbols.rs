use super::lexeme::Lexeme;

pub(super) struct TemplateSymbols;

impl TemplateSymbols {
    pub const CAST: &'static str = "as";
    pub const MACRO: char = '!';
    pub const MEMBER: char = '.';
    pub const PATH_SEPARATOR: char = ':';
    pub const GROUP: char = '(';
    pub const GROUP_END: char = ')';
    pub const INDEX: char = '[';
    pub const INDEX_END: char = ']';
    pub const NEGATION: char = '-';
    pub const SEPARATOR: char = ',';
    pub const ASSIGNMENT: char = '=';
    pub const GENERICS_START: char = '<';
    pub const GENERICS_END: char = '>';
    pub const TRY: char = '?';

    pub fn ends_a_value(lexeme: &Lexeme) -> bool {
        match lexeme {
            Lexeme::Symbol(symbol) => {
                matches!(*symbol, Self::GROUP_END | Self::INDEX_END | Self::TRY)
            }
            Lexeme::Word(word) => *word != Self::CAST,
            Lexeme::Argument(_) | Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => true,
        }
    }
}
