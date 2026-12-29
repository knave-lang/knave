use super::body_linker::BodyLinker;
use super::links::{Global, Links, PendingDefinition};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::run::node::LinkedProgram;
use crate::run::problems::{RunProblems, UninterpretedForm};
use crate::source::Span;
use crate::types::{Type, TypedDefinition, TypedExprKind, TypedLeaf, TypedProgram};

pub struct ProgramLinker<'p> {
    program: &'p TypedProgram,
    links: Links<'p>,
}

impl<'p> ProgramLinker<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            links: Links::new(program),
        }
    }

    pub fn link(mut self, entry_file: Span) -> Result<LinkedProgram, Diagnostic> {
        let entry = self.entry(entry_file)?;
        while let Some(pending) = self.links.next_pending() {
            self.link_definition(&pending)?;
        }
        Ok(self.links.into_program(entry))
    }

    fn entry(&mut self, entry_file: Span) -> Result<usize, Diagnostic> {
        let main = self.program.ownership.reach.required_main(entry_file)?;
        let written = self.written_at(main).unwrap_or(entry_file);
        let Some(Global::Function(function)) = self.links.global(main, written) else {
            unreachable!("the reached `main` is a function")
        };
        Ok(function)
    }

    fn written_at(&self, main: BindingId) -> Option<Span> {
        (self.program.entry_module().definitions.iter())
            .find(|definition| definition.binding == main)
            .map(|definition| definition.span)
    }

    fn check_main(main: &TypedDefinition) -> Result<(), Diagnostic> {
        Self::check_parameters(main)?;
        Self::check_result(main)
    }

    fn check_parameters(main: &TypedDefinition) -> Result<(), Diagnostic> {
        let parameter = match &main.value.kind {
            TypedExprKind::Fn(lambda) => lambda.params.first(),
            _ => None,
        };
        parameter.map_or(Ok(()), |parameter| {
            Err(RunProblems::uninterpreted(
                UninterpretedForm::MAIN_PARAMETER,
                parameter.span,
            ))
        })
    }

    fn check_result(main: &TypedDefinition) -> Result<(), Diagnostic> {
        match &main.value.ty {
            Type::Function(_, _, result) if **result == Type::unit() => Ok(()),
            _ => Err(RunProblems::uninterpreted(
                UninterpretedForm::MAIN_RESULT,
                main.span,
            )),
        }
    }

    fn link_definition(&mut self, pending: &PendingDefinition<'p>) -> Result<(), Diagnostic> {
        let definition = pending.definition;
        if self.program.entry_function == Some(definition.binding) {
            Self::check_main(definition)?;
        }
        let linker = BodyLinker::new(self.program, &mut self.links, pending.sites);
        let linked = match &definition.value.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(_)) => return Ok(()),
            TypedExprKind::Fn(lambda) => linker.function(definition, lambda)?,
            _ => linker.constant(&definition.value)?,
        };
        self.links.link(&pending.global, linked);
        Ok(())
    }
}
