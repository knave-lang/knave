use super::rust_name::RustName;
use super::rust_token::RustToken;
use crate::core::lexeme::Lexeme;
use crate::core::template_paths::TemplatePaths;
use crate::core::template_tokens::Unsupported;

pub(super) struct ReadName<'t> {
    pub name: RustName<'t>,
    pub is_in_a_path: bool,
}

#[derive(PartialEq, Eq)]
enum Block {
    Code,
    ImportTree,
}

pub(super) struct NameReader<'l, 't> {
    tokens: &'l [RustToken<'t>],
    open_blocks: Vec<Block>,
    names: Vec<ReadName<'t>>,
    is_importing: bool,
}

impl<'l, 't> NameReader<'l, 't> {
    const IMPORT: &'static str = "use";
    const IMPORT_END: char = ';';
    const EXTERNAL: &'static str = "extern";
    const CRATE: &'static str = "crate";
    const ALIAS: &'static str = "as";
    const TYPE_ARGUMENTS_START: char = '<';
    const BLOCK_START: char = '{';
    const BLOCK_END: char = '}';
    const BINDING: char = '=';
    const LIFETIME: char = '\'';
    const RAW_NAME: char = '#';

    pub fn new(tokens: &'l [RustToken<'t>]) -> Self {
        Self {
            tokens,
            open_blocks: Vec::new(),
            names: Vec::new(),
            is_importing: false,
        }
    }

    pub fn read(mut self) -> Result<Vec<ReadName<'t>>, Unsupported> {
        for (position, token) in self.tokens.iter().enumerate() {
            if self.is_unclear(position, *token) {
                return Err(Unsupported);
            }
            match token {
                RustToken::Lexeme(Lexeme::Word(word)) => self.read_word(position, word),
                RustToken::Lexeme(Lexeme::Symbol(symbol)) => self.read_symbol(position, *symbol),
                _ => {}
            }
        }
        Ok(self.names)
    }

    fn is_unclear(&self, position: usize, token: RustToken<'t>) -> bool {
        match token {
            RustToken::PathSeparator => !self.follows_a_segment(position),
            RustToken::Lexeme(Lexeme::Symbol(Self::LIFETIME)) => !self.is_word_at(position + 1),
            RustToken::Lexeme(Lexeme::Text | Lexeme::Character) => {
                self.may_follow_a_literal_suffix_or_a_raw_name(position)
            }
            RustToken::Lexeme(_) => false,
        }
    }

    fn read_word(&mut self, position: usize, word: &'t str) {
        if self.starts_an_import(position, word) {
            self.is_importing = true;
        } else if !TemplatePaths::is_keyword(word) && self.starts_a_name(position) {
            self.names.push(ReadName {
                name: RustName::new(word, self.second_segment(position)),
                is_in_a_path: self.is_in_a_path(position),
            });
        }
    }

    fn read_symbol(&mut self, position: usize, symbol: char) {
        match symbol {
            Self::IMPORT_END => self.is_importing = false,
            Self::BLOCK_START => self.open_block(position),
            Self::BLOCK_END => {
                self.open_blocks.pop();
            }
            _ => {}
        }
    }

    fn follows_a_segment(&self, position: usize) -> bool {
        self.word_before(position)
            .is_some_and(|word| !TemplatePaths::is_keyword(word))
            && !self.is_a_lifetime(position - 1)
    }

    fn may_follow_a_literal_suffix_or_a_raw_name(&self, position: usize) -> bool {
        self.before(position).is_some_and(|token| {
            matches!(
                token,
                RustToken::Lexeme(
                    Lexeme::Text | Lexeme::Character | Lexeme::Symbol(Self::RAW_NAME)
                )
            )
        })
    }

    fn starts_an_import(&self, position: usize, word: &str) -> bool {
        word == Self::IMPORT
            || word == Self::CRATE && self.word_before(position) == Some(Self::EXTERNAL)
    }

    fn starts_a_name(&self, position: usize) -> bool {
        let continues = match self.before(position) {
            Some(RustToken::PathSeparator) => true,
            _ if self.word_before(position) == Some(Self::ALIAS) => self.is_importing,
            _ => self.is_a_lifetime(position) || self.is_in_an_import_tree(),
        };
        !continues && !self.is_symbol_at(position + 1, Self::BINDING)
    }

    fn is_a_lifetime(&self, word: usize) -> bool {
        let first_token = match self.before(word) {
            Some(token) if token.is_symbol(Self::RAW_NAME) => word.saturating_sub(2),
            _ => word,
        };
        self.before(first_token)
            .is_some_and(|token| token.is_symbol(Self::LIFETIME))
    }

    fn is_in_an_import_tree(&self) -> bool {
        self.open_blocks.last() == Some(&Block::ImportTree)
    }

    fn second_segment(&self, position: usize) -> Option<&'t str> {
        self.is_separator_at(position + 1)
            .then(|| self.tokens.get(position + 2)?.word())
            .flatten()
    }

    fn is_in_a_path(&self, position: usize) -> bool {
        self.is_importing
            || self.is_separator_at(position + 1)
                && !self.is_symbol_at(position + 2, Self::TYPE_ARGUMENTS_START)
    }

    fn open_block(&mut self, position: usize) {
        let continues_a_path = self.before(position) == Some(RustToken::PathSeparator);
        self.open_blocks.push(match continues_a_path {
            true => Block::ImportTree,
            false => Block::Code,
        });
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

    fn is_word_at(&self, position: usize) -> bool {
        (self.tokens.get(position)).is_some_and(|token| token.word().is_some())
    }

    fn is_symbol_at(&self, position: usize, symbol: char) -> bool {
        (self.tokens.get(position)).is_some_and(|token| token.is_symbol(symbol))
    }
}
