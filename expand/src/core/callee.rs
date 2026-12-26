use super::lexeme::Lexeme;
use super::standard_macro::StandardMacro;

pub(super) enum Callee {
    Macro(Option<StandardMacro>),
    FunctionThatLeaves,
    Other,
}

impl Callee {
    const MACRO_MARK: Lexeme<'static> = Lexeme::Symbol('!');
    const COLON: Lexeme<'static> = Lexeme::Symbol(':');
    const WORDS_BEFORE_A_NEGATION: [&'static str; 6] =
        ["break", "if", "in", "match", "return", "while"];
    const STANDARD_CRATES: [&'static str; 3] = ["std", "core", "alloc"];
    const FUNCTIONS_THAT_LEAVE: [[&'static str; 2]; 5] = [
        ["hint", "unreachable_unchecked"],
        ["panic", "panic_any"],
        ["panic", "resume_unwind"],
        ["process", "abort"],
        ["process", "exit"],
    ];

    pub fn before_an_opener(lexemes: &[Lexeme<'_>]) -> Self {
        match lexemes {
            [name @ .., Self::MACRO_MARK] if Self::names_a_macro(name) => {
                Self::Macro(Self::standard_macro(&Self::path_ending(name)))
            }
            _ if Self::leaves(&Self::path_ending(lexemes)) => Self::FunctionThatLeaves,
            _ => Self::Other,
        }
    }

    fn names_a_macro(lexemes: &[Lexeme<'_>]) -> bool {
        matches!(lexemes.last(), Some(Lexeme::Word(name))
            if !Self::WORDS_BEFORE_A_NEGATION.contains(name))
    }

    fn standard_macro(path: &[&str]) -> Option<StandardMacro> {
        match path {
            [name] => StandardMacro::named(name),
            [first, .., name] if Self::STANDARD_CRATES.contains(first) => {
                StandardMacro::named(name)
            }
            _ => None,
        }
    }

    fn leaves(path: &[&str]) -> bool {
        match path {
            [first, function @ ..] => {
                Self::STANDARD_CRATES.contains(first)
                    && (Self::FUNCTIONS_THAT_LEAVE.iter()).any(|leaving| leaving == function)
            }
            [] => false,
        }
    }

    fn path_ending<'t>(lexemes: &[Lexeme<'t>]) -> Vec<&'t str> {
        let [outer @ .., Lexeme::Word(name)] = lexemes else {
            return Vec::new();
        };
        let mut path = match outer {
            [module @ .., Self::COLON, Self::COLON] => Self::path_ending(module),
            _ => Vec::new(),
        };
        path.push(name);
        path
    }
}
