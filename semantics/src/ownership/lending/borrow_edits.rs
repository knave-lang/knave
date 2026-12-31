use rustc_hash::FxHashSet;

use super::lender::Lender;
use super::lent_value_problems::LentValueProblems;
use super::parameter_place::ParameterPlace;
use super::written_type::WrittenType;
use crate::core::{BindingArena, BindingId, ModuleId, ReferenceKind};
use crate::diagnostic::{ProposedEdit, Suggestion};
use crate::modules::ModuleOrigin;
use crate::ownership::written_functions::WrittenFunctions;
use crate::types::{DefinitionTable, Type, TypedBinder, TypedLambda, TypedProgram};

pub struct BorrowEdits<'p> {
    definitions: &'p DefinitionTable<'p>,
    bindings: &'p BindingArena,
    written: WrittenFunctions<'p>,
    project_modules: FxHashSet<ModuleId>,
}

type WrittenParameter<'b> = (&'b TypedBinder, WrittenType);

impl<'p> BorrowEdits<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            definitions,
            bindings: &program.bindings,
            written: WrittenFunctions::new(program),
            project_modules: (program.modules.iter())
                .filter(|module| {
                    ModuleOrigin::new(&module.path, module.library.as_deref()).is_project()
                })
                .map(|module| module.id)
                .collect(),
        }
    }

    pub fn of(&self, lender: &Lender, place: ParameterPlace) -> Vec<ProposedEdit> {
        self.found_for(lender, place).unwrap_or_default()
    }

    fn found_for(&self, lender: &Lender, place: ParameterPlace) -> Option<Vec<ProposedEdit>> {
        let lambda = self.project_function(place.function)?;
        let parameter = self.unwritten(lambda.params.get(place.position)?)?;
        let read = vec![(
            parameter,
            WrittenType::borrow(ReferenceKind::Shared, parameter.span),
        )];
        let edits = std::iter::once(read).chain(self.changed(lender, lambda, parameter));
        Some(
            edits
                .filter_map(|written| self.proposed(place.function, written))
                .collect(),
        )
    }

    fn project_function(&self, function: BindingId) -> Option<&'p TypedLambda> {
        let entry = self.definitions.entry(function)?;
        let (_, lambda) = entry.definition.with_lambda()?;
        (self.project_modules.contains(&entry.module)).then_some(lambda)
    }

    fn changed<'b>(
        &self,
        lender: &Lender,
        lambda: &'b TypedLambda,
        parameter: &'b TypedBinder,
    ) -> Option<Vec<WrittenParameter<'b>>> {
        let borrowed = WrittenType::borrow(ReferenceKind::Mutable, parameter.span);
        let functions = (lambda.params.iter())
            .filter(|taker| lender.lends_to(taker.binding))
            .map(|taker| {
                let ty = Self::borrowing_function(lender, self.unwritten(taker)?)?;
                Some((taker, ty))
            });
        std::iter::once(Some((parameter, borrowed)))
            .chain(functions)
            .collect()
    }

    fn borrowing_function(lender: &Lender, taker: &TypedBinder) -> Option<WrittenType> {
        let Type::Function(kind, parameters, _) = &taker.ty else {
            return None;
        };
        let parameters = (0..parameters.len())
            .map(|position| ParameterPlace {
                function: taker.binding,
                position,
            })
            .map(|place| {
                if lender.takers.contains(&place) {
                    WrittenType::borrow(ReferenceKind::Mutable, taker.span)
                } else {
                    WrittenType::hole(taker.span)
                }
            })
            .collect();
        Some(WrittenType::function(*kind, parameters, taker.span))
    }

    fn proposed(
        &self,
        function: BindingId,
        written: Vec<WrittenParameter<'_>>,
    ) -> Option<ProposedEdit> {
        let (lent, _) = written.first()?;
        let suggestion = (written.iter())
            .map(|parameter| self.annotation(parameter))
            .reduce(Suggestion::and)?;
        Some(ProposedEdit {
            help: LentValueProblems::borrow_help(
                self.name(lent.binding),
                self.written.name(function)?,
                suggestion,
            ),
            function,
            types: (written.into_iter())
                .map(|(parameter, ty)| (parameter.binding, ty.into_expr()))
                .collect(),
        })
    }

    fn annotation(&self, (parameter, ty): &WrittenParameter<'_>) -> Suggestion {
        let name = self.name(parameter.binding);
        Suggestion::new(parameter.span, format!("({name} {})", ty.pasted()))
    }

    fn unwritten<'b>(&self, parameter: &'b TypedBinder) -> Option<&'b TypedBinder> {
        let is_the_users = !(self.bindings.origins().of(parameter.binding)).is_introduced();
        (is_the_users && !parameter.annotated).then_some(parameter)
    }

    fn name(&self, binding: BindingId) -> &'p str {
        self.bindings.get(binding).name()
    }
}
