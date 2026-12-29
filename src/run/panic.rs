use crate::source::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panic {
    message: String,
    call: Option<Span>,
}

impl Panic {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            call: None,
        }
    }

    pub fn reached_by(self, call: Option<Span>) -> Self {
        Self {
            call: self.call.or(call),
            ..self
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn call(&self) -> Option<Span> {
        self.call
    }
}

#[cfg(test)]
mod tests {
    use super::Panic;
    use crate::source::{SourceId, Span};

    #[test]
    fn the_innermost_call_with_a_place_names_the_panic() {
        let inner = Span::new(SourceId::new(0), 4..9);
        let outer = Span::new(SourceId::new(0), 0..20);
        let panic = Panic::new("attempt to add with overflow")
            .reached_by(None)
            .reached_by(Some(inner))
            .reached_by(Some(outer));
        assert_eq!(panic.call(), Some(inner));
        assert_eq!(panic.message(), "attempt to add with overflow");
    }
}
