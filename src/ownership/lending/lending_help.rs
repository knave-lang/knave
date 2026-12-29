use super::lent_parameter::Lender;
use super::parameter_place::ParameterPlace;
use crate::core::{BindingArena, BindingId, ReferenceKind};
use crate::diagnostic::{Help, Suggestion};
use crate::ownership::written_functions::WrittenFunctions;
use crate::types::{DefinitionTable, Type, TypedBinder, TypedLambda, TypedProgram};

pub struct LendingHelp<'p> {
    definitions: &'p DefinitionTable<'p>,
    bindings: &'p BindingArena,
    written: WrittenFunctions<'p>,
}

impl<'p> LendingHelp<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            definitions,
            bindings: &program.bindings,
            written: WrittenFunctions::new(program),
        }
    }

    pub fn of(
        &self,
        lender: &Lender,
        place: ParameterPlace,
        borrow: ReferenceKind,
    ) -> Option<Help> {
        let function = self.written.name(place.function)?;
        let lambda = self.lambda(place.function)?;
        let parameter = self.unwritten_parameter(lambda, lender.parameter)?;
        let functions = self.unwritten_functions(lambda, lender)?;
        let borrowed = self.typed(parameter, &format!("({} _)", borrow.keyword()));
        let written = match borrow {
            ReferenceKind::Shared => borrowed,
            ReferenceKind::Mutable => self.with_written_functions(borrowed, lender, functions),
        };
        let message = Self::message(function, self.name(parameter.binding), borrow);
        Some(Help::new(message).with_suggestion(written))
    }

    fn lambda(&self, function: BindingId) -> Option<&'p TypedLambda> {
        let (_, lambda) = self.definitions.definition(function)?.with_lambda()?;
        Some(lambda)
    }

    fn unwritten_parameter<'b>(
        &self,
        lambda: &'b TypedLambda,
        parameter: BindingId,
    ) -> Option<&'b TypedBinder> {
        (lambda.params.iter())
            .find(|binder| binder.binding == parameter)
            .and_then(|binder| self.unwritten(binder))
    }

    fn unwritten_functions<'b>(
        &self,
        lambda: &'b TypedLambda,
        lender: &Lender,
    ) -> Option<Vec<&'b TypedBinder>> {
        (lambda.params.iter())
            .filter(|parameter| lender.lends_to(parameter.binding))
            .map(|parameter| self.unwritten(parameter))
            .collect()
    }

    fn with_written_functions(
        &self,
        borrowed: Suggestion,
        lender: &Lender,
        functions: Vec<&TypedBinder>,
    ) -> Suggestion {
        (functions.into_iter())
            .filter_map(|taker| Some(self.typed(taker, &Self::borrowing_function(lender, taker)?)))
            .fold(borrowed, Suggestion::and)
    }

    fn message(function: &str, parameter: &str, borrow: ReferenceKind) -> String {
        let lent = match borrow {
            ReferenceKind::Shared => "only reads it",
            ReferenceKind::Mutable => "borrows it",
        };
        format!(
            "write the type of `{parameter}` as a borrow, because every function that `{function}` passes it to {lent}"
        )
    }

    fn unwritten<'b>(&self, binder: &'b TypedBinder) -> Option<&'b TypedBinder> {
        let is_the_users = !self.bindings.origins().of(binder.binding).is_introduced();
        (is_the_users && !binder.annotated).then_some(binder)
    }

    fn typed(&self, binder: &TypedBinder, written: &str) -> Suggestion {
        let name = self.name(binder.binding);
        Suggestion::new(binder.span, format!("({name} {written})"))
    }

    fn borrowing_function(lender: &Lender, taker: &TypedBinder) -> Option<String> {
        let Type::Function(kind, parameters, _) = &taker.ty else {
            return None;
        };
        let parameters: Vec<&str> = (0..parameters.len())
            .map(|position| ParameterPlace {
                function: taker.binding,
                position,
            })
            .map(|place| {
                if lender.takers.contains(&place) {
                    "(mut _)"
                } else {
                    "_"
                }
            })
            .collect();
        Some(format!("({} ({}) _)", kind.name(), parameters.join(" ")))
    }

    fn name(&self, binding: BindingId) -> &'p str {
        self.bindings.get(binding).name()
    }
}
