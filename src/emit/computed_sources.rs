use super::demand::Settling;
use super::instantiation::Instantiation;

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

    pub(super) fn is_empty(&self) -> bool {
        self.open.is_empty() && self.literal.is_empty()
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
