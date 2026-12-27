use super::field_reader::FieldReader;
use super::reader_places::ReaderPlaces;
use crate::core::ReferenceKind;
use crate::types::copy::CopyRules;
use crate::types::modes::{CalledDefinitions, CopiedParameters, FunctionTable, ModeInference};
use crate::types::passing::{ParameterModes, PassedCall};
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedProgram};

pub(in crate::types) struct LendingReaders<'p> {
    program: &'p TypedProgram,
}

impl<'p> LendingReaders<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(in crate::types) fn parameter_modes(&self, readers: &[FieldReader]) -> ParameterModes {
        let lending = self.among(readers);
        if lending.is_empty() {
            return ParameterModes::default();
        }
        let callers = lending.into_iter().map(|reader| reader.binding);
        let reached = CalledDefinitions::new(self.program).reached_from(callers);
        let functions = FunctionTable::of(&reached);
        let copy = CopyRules::new(&self.program.declarations, &self.program.generics);
        let copied = CopiedParameters::of(self.program.ownership.field_copies.placed());
        (ModeInference::new(&functions, copy, &copied).run()).recorded(&functions)
    }

    fn among<'r>(&self, readers: &'r [FieldReader]) -> Vec<&'r FieldReader> {
        let definitions = ProgramDefinitions::new(self.program);
        (readers.iter())
            .filter(|reader| {
                let definition = definitions.find(reader.binding);
                definition.is_some_and(|definition| Self::lends_field(reader, &definition.value))
            })
            .collect()
    }

    fn lends_field(reader: &FieldReader, expr: &TypedExpr) -> bool {
        Self::places_lent_by(expr).any(|place| ReaderPlaces::new(reader).reach(place))
            || (expr.children().into_iter()).any(|child| Self::lends_field(reader, child))
    }

    fn places_lent_by(expr: &TypedExpr) -> impl Iterator<Item = &TypedExpr> {
        let borrowed = match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => Some(place.as_ref()),
            _ => None,
        };
        let passed = PassedCall::of(expr)
            .into_iter()
            .flat_map(|call| call.arguments);
        borrowed
            .into_iter()
            .chain(passed.map(|argument| &argument.value))
    }
}
