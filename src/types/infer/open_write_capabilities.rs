use crate::source::Span;
use crate::types::checker::TypeChecker;
use crate::types::forms::{LiteralParameterDefaults, OpenWrites, VectorBases};
use crate::types::literal_parameters::LiteralParameters;
use crate::types::open_write::OpenWrite;

impl OpenWrites for TypeChecker {
    fn defer_open_write(&mut self, write: OpenWrite) {
        self.deferred.open_writes.push(write);
    }
}

impl VectorBases for TypeChecker {
    fn is_vector_base(&self, span: Span) -> bool {
        self.deferred.vector_bases.contains(&span)
    }
}

impl LiteralParameterDefaults for TypeChecker {
    fn defaults_literal_parameters(&self) -> bool {
        self.collected.literals.literal_parameters() == LiteralParameters::Default
    }
}
