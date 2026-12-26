use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InferredRead {
    read: Span,
    stage: ReadStage,
    references: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadStage {
    Open,
    Generalized,
    Settled,
}

impl InferredRead {
    pub fn open(read: Span) -> Self {
        Self {
            read,
            stage: ReadStage::Open,
            references: 0,
        }
    }

    pub fn settled(read: Span) -> Self {
        Self {
            read,
            stage: ReadStage::Settled,
            references: 0,
        }
    }

    pub fn generalized(self) -> Self {
        match self.stage {
            ReadStage::Open => Self {
                stage: ReadStage::Generalized,
                ..self
            },
            ReadStage::Generalized | ReadStage::Settled => self,
        }
    }

    pub fn through(self, references: usize) -> Self {
        match self.stage {
            ReadStage::Open => Self {
                references: self.references + references,
                ..self
            },
            ReadStage::Generalized | ReadStage::Settled => self,
        }
    }

    pub fn references(&self) -> usize {
        self.references
    }

    pub fn read(&self) -> Span {
        self.read
    }

    pub fn stage(&self) -> ReadStage {
        self.stage
    }
}

#[cfg(test)]
mod tests {
    use super::InferredRead;
    use crate::source::{SourceId, Span};

    struct ReadFixture;

    impl ReadFixture {
        fn span() -> Span {
            Span::new(SourceId::new(0), 0..1)
        }
    }

    #[test]
    fn an_open_read_counts_the_references_around_its_owner() {
        let read = InferredRead::open(ReadFixture::span())
            .through(1)
            .through(2);
        assert_eq!(read.references(), 3);
    }

    #[test]
    fn a_generalized_read_keeps_the_references_of_its_own_body() {
        let read = (InferredRead::open(ReadFixture::span()).through(1)).generalized();
        assert_eq!(read.through(1).references(), 1);
    }
}
