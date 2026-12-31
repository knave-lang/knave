use crate::core::lexeme::Lexeme;

pub(super) struct NamedMacros<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
}

impl<'l, 't> NamedMacros<'l, 't> {
    const STANDARD_CRATES: [Lexeme<'static>; 3] = [
        Lexeme::Word("std"),
        Lexeme::Word("core"),
        Lexeme::Word("alloc"),
    ];
    const DECLARATIONS: [Lexeme<'static>; 2] =
        [Lexeme::Word("macro_rules"), Lexeme::Word("extern")];
    const ATTRIBUTE: [Lexeme<'static>; 2] = [Lexeme::Symbol('#'), Lexeme::Symbol('[')];
    const MACRO_MARK: Lexeme<'static> = Lexeme::Symbol('!');
    const PATH_SEPARATOR: Lexeme<'static> = Lexeme::Symbol(':');
    const IMPORT: Lexeme<'static> = Lexeme::Word("use");
    const IMPORT_END: Lexeme<'static> = Lexeme::Symbol(';');
    const RENAMING: Lexeme<'static> = Lexeme::Word("as");
    const UNNAMED: Lexeme<'static> = Lexeme::Word("_");

    pub(super) fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self { lexemes }
    }

    pub(super) fn may_be_others(&self) -> bool {
        self.declares_a_macro()
            || self.lexemes.windows(2).any(|pair| pair == Self::ATTRIBUTE)
            || self.imports().any(Self::may_bring_a_macro)
            || self.calls_one_of_another_crate()
    }

    fn declares_a_macro(&self) -> bool {
        (Self::DECLARATIONS.iter()).any(|declaration| self.lexemes.contains(declaration))
    }

    fn imports(&self) -> impl Iterator<Item = &'l [Lexeme<'t>]> {
        (self.lexemes)
            .split(|lexeme| *lexeme == Self::IMPORT)
            .skip(1)
            .filter_map(|rest| rest.split(|lexeme| *lexeme == Self::IMPORT_END).next())
    }

    fn may_bring_a_macro(import: &[Lexeme]) -> bool {
        let is_standard =
            (import.first()).is_some_and(|first| Self::STANDARD_CRATES.contains(first));
        !is_standard
            || (import.windows(2)).any(|pair| pair[0] == Self::RENAMING && pair[1] != Self::UNNAMED)
    }

    fn calls_one_of_another_crate(&self) -> bool {
        (self.lexemes.iter().enumerate())
            .filter(|(_, lexeme)| **lexeme == Self::MACRO_MARK)
            .map(|(mark, _)| &self.lexemes[..mark])
            .any(|path| Self::is_qualified(path) && !Self::starts_in_a_standard_crate(path))
    }

    fn is_qualified(path: &[Lexeme]) -> bool {
        matches!(
            path,
            [
                _,
                ..,
                Self::PATH_SEPARATOR,
                Self::PATH_SEPARATOR,
                Lexeme::Word(_)
            ]
        )
    }

    fn starts_in_a_standard_crate(path: &[Lexeme]) -> bool {
        match path {
            [
                outer @ ..,
                Self::PATH_SEPARATOR,
                Self::PATH_SEPARATOR,
                Lexeme::Word(_),
            ] if Self::ends_in_a_segment(outer) => Self::starts_in_a_standard_crate(outer),
            [.., first] => Self::STANDARD_CRATES.contains(first),
            [] => false,
        }
    }

    fn ends_in_a_segment(path: &[Lexeme]) -> bool {
        matches!(path, [.., Lexeme::Word(_) | Lexeme::Argument(_)])
    }
}
