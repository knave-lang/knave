use super::fixity::Fixity;
use super::instantiation::Instantiation;
use super::need::Settling;

#[derive(Clone, Default)]
pub(super) struct ComputedSources {
    open: Vec<Instantiation>,
    literal: Vec<Instantiation>,
}

impl ComputedSources {
    pub(super) fn of_open(open: Vec<Instantiation>) -> Self {
        Self {
            open,
            literal: Vec::new(),
        }
    }

    pub(super) fn of_literal(literal: Vec<Instantiation>) -> Self {
        Self {
            open: Vec::new(),
            literal,
        }
    }

    pub(super) fn joined(mut self, other: Self) -> Self {
        self.open.extend(other.open);
        self.literal.extend(other.literal);
        self
    }

    pub(super) fn retained(mut self, is_kept: impl Fn(&Instantiation) -> bool) -> Self {
        self.open.retain(&is_kept);
        self.literal.retain(&is_kept);
        self
    }

    pub(super) fn fixity(&self) -> Fixity {
        if !self.open.is_empty() {
            Fixity::Derived
        } else if !self.literal.is_empty() {
            Fixity::FallbackLiteral
        } else {
            Fixity::Evident
        }
    }

    pub(super) fn read_by(&self, settling: Settling) -> Vec<Instantiation> {
        match settling {
            Settling::Named => [&self.open[..], &self.literal].concat(),
            Settling::MatchedByLiteral => Vec::new(),
            _ if settling >= Settling::Read => self.open.clone(),
            _ => Vec::new(),
        }
    }

    pub(super) fn after(self, settling: Settling) -> Self {
        match settling {
            Settling::Settled => Self::default(),
            Settling::Literal | Settling::LiteralWaits(_) | Settling::MatchedByLiteral => {
                Self::of_literal([self.open, self.literal].concat())
            }
            _ => self,
        }
    }
}
