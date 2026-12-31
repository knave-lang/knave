use super::name_groups::{NameGroup, NameGroups};
use super::rust_name::RustName;
use super::rust_token::RustToken;
use crate::core::lexeme::Lexeme;
use crate::core::template_paths::TemplatePaths;

pub(super) struct ReadName<'t> {
    pub name: RustName<'t>,
    pub is_in_a_path: bool,
    position: usize,
}

pub(super) struct NameReader<'l, 't> {
    tokens: &'l [RustToken<'t>],
    groups: NameGroups,
    names: Vec<ReadName<'t>>,
    is_importing: bool,
    end_of_type_arguments: Option<usize>,
}

impl<'l, 't> NameReader<'l, 't> {
    const IMPORT: &'static str = "use";
    const EXTERNAL: &'static str = "extern";
    const CRATE: &'static str = "crate";
    const ALIAS: &'static str = "as";
    const TYPE_ARGUMENTS_START: char = '<';
    const BLOCK_START: char = '{';
    const BINDING: char = '=';
    const MEMBER: char = '.';
    const LIFETIME: char = '\'';
    const RAW_NAME: char = '#';
    const OPERAND_ENDS: &'static str = ")]}?<>";

    pub fn new(tokens: &'l [RustToken<'t>], outermost: NameGroup) -> Self {
        Self {
            tokens,
            groups: NameGroups::within(outermost),
            names: Vec::new(),
            is_importing: false,
            end_of_type_arguments: None,
        }
    }

    pub fn read(mut self) -> Vec<ReadName<'t>> {
        for (position, token) in self.tokens.iter().enumerate() {
            match token {
                RustToken::Lexeme(Lexeme::Word(word)) => self.read_word(position, word),
                RustToken::Lexeme(Lexeme::Symbol(symbol)) => self.read_symbol(position, *symbol),
                _ => {}
            }
        }
        self.names
    }

    fn read_word(&mut self, position: usize, word: &'t str) {
        if self.starts_an_import(position, word) {
            self.is_importing = true;
        } else if !TemplatePaths::is_keyword(word) && self.starts_a_name(position) {
            self.names.push(ReadName {
                name: RustName::new(word, self.second_segment(position)),
                is_in_a_path: self.is_in_a_path(position),
                position,
            });
        }
    }

    fn read_symbol(&mut self, position: usize, symbol: char) {
        match symbol {
            ';' => self.is_importing = false,
            '(' | '[' => self.groups.open_nested(),
            Self::BLOCK_START => self.open_block(position),
            ')' | ']' | '}' => self.groups.close_delimited(),
            Self::TYPE_ARGUMENTS_START => self.open_type_arguments(position),
            '>' => self.close_type_arguments(position),
            _ => {}
        }
    }

    fn starts_an_import(&self, position: usize, word: &str) -> bool {
        word == Self::IMPORT
            || word == Self::CRATE && self.word_before(position) == Some(Self::EXTERNAL)
    }

    fn starts_a_name(&self, position: usize) -> bool {
        let continues = match self.before(position) {
            Some(RustToken::PathSeparator) => self.path_continues_after(position - 1),
            Some(token) if token.is_symbol(Self::MEMBER) || token.is_symbol(Self::LIFETIME) => true,
            _ if self.word_before(position) == Some(Self::ALIAS) => self.is_importing,
            _ => self.groups.hold_an_import_tree(),
        };
        !continues && !self.is_symbol_at(position + 1, Self::BINDING)
    }

    fn path_continues_after(&self, separator: usize) -> bool {
        let Some(end) = separator.checked_sub(1) else {
            return false;
        };
        self.end_of_type_arguments == Some(end)
            || self.tokens[end].word().is_some() && !self.is_keyword_at(end)
    }

    fn second_segment(&self, position: usize) -> Option<&'t str> {
        self.is_separator_at(position + 1)
            .then(|| self.tokens.get(position + 2)?.word())
            .flatten()
    }

    fn is_in_a_path(&self, position: usize) -> bool {
        self.is_importing
            || self.before(position) == Some(RustToken::PathSeparator)
            || self.is_separator_at(position + 1)
                && !self.is_symbol_at(position + 2, Self::TYPE_ARGUMENTS_START)
    }

    fn open_block(&mut self, position: usize) {
        let is_a_tree =
            self.is_importing && self.before(position) == Some(RustToken::PathSeparator);
        self.groups.open(match is_a_tree {
            true => NameGroup::ImportTree,
            false => NameGroup::Code,
        });
    }

    fn open_type_arguments(&mut self, position: usize) {
        if self.groups.hold_types() || !self.is_after_an_operand(position) {
            let first_name = self.first_name_of_the_path_at(position);
            self.groups.open(NameGroup::TypeArguments { first_name });
        }
    }

    fn is_after_an_operand(&self, position: usize) -> bool {
        match self.before(position) {
            Some(RustToken::Lexeme(Lexeme::Symbol(symbol))) => Self::OPERAND_ENDS.contains(symbol),
            Some(RustToken::Lexeme(Lexeme::Word(_))) => !self.is_keyword_at(position - 1),
            Some(RustToken::Lexeme(_)) => true,
            _ => false,
        }
    }

    fn first_name_of_the_path_at(&self, type_arguments: usize) -> usize {
        let continues_a_path = self.before(type_arguments) == Some(RustToken::PathSeparator);
        let names_the_path =
            |name: &ReadName| continues_a_path && name.position + 2 == type_arguments;
        let count = self.names.len();
        match self.names.last().is_some_and(names_the_path) {
            true => count - 1,
            false => count,
        }
    }

    fn close_type_arguments(&mut self, position: usize) {
        let Some(first_name) = self.groups.close_type_arguments() else {
            return;
        };
        self.end_of_type_arguments = Some(position);
        if self.is_separator_at(position + 1) {
            for name in &mut self.names[first_name..] {
                name.is_in_a_path = true;
            }
        }
    }

    fn is_keyword_at(&self, position: usize) -> bool {
        let is_a_member_or_raw = self
            .before(position)
            .is_some_and(|token| token.is_symbol(Self::MEMBER) || token.is_symbol(Self::RAW_NAME));
        !is_a_member_or_raw && (self.tokens[position].word()).is_some_and(TemplatePaths::is_keyword)
    }

    fn word_before(&self, position: usize) -> Option<&'t str> {
        self.before(position)?.word()
    }

    fn before(&self, position: usize) -> Option<RustToken<'t>> {
        self.tokens.get(position.checked_sub(1)?).copied()
    }

    fn is_separator_at(&self, position: usize) -> bool {
        self.tokens.get(position) == Some(&RustToken::PathSeparator)
    }

    fn is_symbol_at(&self, position: usize, symbol: char) -> bool {
        (self.tokens.get(position)).is_some_and(|token| token.is_symbol(symbol))
    }
}
