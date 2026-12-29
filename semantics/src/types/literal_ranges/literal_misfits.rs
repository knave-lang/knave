use super::literal_fit::LiteralFit;
use super::passed_numbers::PassedNumbers;
use super::written_number::WrittenNumber;
use super::written_numbers::WrittenNumbers;
use crate::core::PrimitiveType;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::admissible_types::AdmissibleTypes;
use crate::types::display::TypeDisplay;
use crate::types::function_uses::{TypeCarrier, TypeOrigin};
use crate::types::pinning::{InstantiationReport, OriginSearch};
use crate::types::problems::{LiteralMisfitProblems, LiteralRangeProblems};
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedExpr, TypedProgram};

pub struct LiteralMisfits<'p> {
    report: &'p InstantiationReport,
    typed: &'p TypedProgram,
    passed: PassedNumbers<'p>,
    found: Vec<(WrittenNumber<'p>, GenericId)>,
}

impl<'p> LiteralMisfits<'p> {
    pub fn of(report: &'p InstantiationReport, typed: &'p TypedProgram) -> Self {
        let admissible = AdmissibleTypes::new(&typed.generics, typed.declarations.traits().table());
        let mut misfits = Self {
            report,
            typed,
            passed: PassedNumbers::new(report.uses(), admissible),
            found: Vec::new(),
        };
        misfits.definitions();
        misfits
    }

    fn definitions(&mut self) {
        for definition in ProgramDefinitions::new(self.typed).reached() {
            if self.takes_literals(definition) {
                self.expr(&definition.value);
                for operand in self.typed.type_texts.operands_of(definition.binding) {
                    self.expr(&operand.value);
                }
            }
        }
    }

    fn takes_literals(&self, definition: &TypedDefinition) -> bool {
        (self.report.uses().of(definition.binding))
            .is_some_and(|uses| !uses.target().literals().is_empty())
    }

    fn expr(&mut self, expr: &'p TypedExpr) {
        WrittenNumbers::directly_in(expr).visit(&mut |written| self.number(written));
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn number(&mut self, written: WrittenNumber<'p>) {
        let Type::Generic(literal) = written.ty else {
            return;
        };
        if Self::misfit_among(self.passed.to(*literal), &written).is_some() {
            self.found.push((written, *literal));
        }
    }

    fn misfit_among(
        passed: &[PrimitiveType],
        written: &WrittenNumber<'_>,
    ) -> Option<PrimitiveType> {
        (passed.iter().copied())
            .find(|number| !LiteralFit::fits(written.number.value(), &Type::Primitive(*number)))
    }

    pub fn reported(self, search: impl FnOnce() -> OriginSearch<'p>) -> Result<(), Diagnostics> {
        if self.found.is_empty() {
            return Ok(());
        }
        let origins = search().origins();
        let mut diagnostics = Diagnostics::default();
        for (written, literal) in &self.found {
            for (misfit, origin) in self.first_of_each_misfit(written, origins.of(*literal)) {
                diagnostics.push(self.problem(written, misfit, origin));
            }
        }
        Err(diagnostics)
    }

    fn first_of_each_misfit<'o>(
        &self,
        written: &WrittenNumber<'_>,
        origins: &'o [TypeOrigin],
    ) -> Vec<(PrimitiveType, &'o TypeOrigin)> {
        let mut first: Vec<(PrimitiveType, &'o TypeOrigin)> = Vec::new();
        for origin in origins {
            let numbers = self.passed.of_type(&origin.ty);
            let Some(misfit) = Self::misfit_among(&numbers, written) else {
                continue;
            };
            match first.iter_mut().find(|(known, _)| *known == misfit) {
                Some((_, known)) if origin.precedes(known) => *known = origin,
                Some(_) => {}
                None => first.push((misfit, origin)),
            }
        }
        first
    }

    fn problem(
        &self,
        written: &WrittenNumber<'_>,
        misfit: PrimitiveType,
        origin: &TypeOrigin,
    ) -> Diagnostic {
        let problems = LiteralRangeProblems::new(written.number, written.span);
        if origin.carried.carrier == TypeCarrier::Default {
            return problems.out_of_range(misfit);
        }
        let TypedProgram {
            bindings,
            generics,
            declarations,
            ..
        } = self.typed;
        let display = TypeDisplay::of_declarations(bindings, generics, declarations);
        let brought = LiteralMisfitProblems::new(bindings, display);
        let mark = brought.mark(misfit, origin);
        brought.with_path(problems.brought_at(mark, misfit), &origin.path)
    }
}
