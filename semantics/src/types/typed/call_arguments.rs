use std::ops::{Deref, DerefMut};

use crate::scope::Scope;

#[derive(Clone, Debug)]
pub struct CallArguments<Argument> {
    arguments: Vec<Argument>,
    passed_by: PassingForm,
}

#[derive(Clone, Copy, Debug)]
enum PassingForm {
    Enclosing,
    OwnCall(Option<Scope>),
}

impl<Argument> CallArguments<Argument> {
    pub(in crate::types) fn of_written_call(
        arguments: Vec<Argument>,
        writing_expansion: Option<Scope>,
    ) -> Self {
        Self {
            arguments,
            passed_by: PassingForm::OwnCall(writing_expansion),
        }
    }

    pub(in crate::types) fn passing_expansion(&self, enclosing: Option<Scope>) -> Option<Scope> {
        match self.passed_by {
            PassingForm::Enclosing => enclosing,
            PassingForm::OwnCall(writing_expansion) => writing_expansion,
        }
    }
}

impl<Argument> From<Vec<Argument>> for CallArguments<Argument> {
    fn from(arguments: Vec<Argument>) -> Self {
        Self {
            arguments,
            passed_by: PassingForm::Enclosing,
        }
    }
}

impl<Argument> From<CallArguments<Argument>> for Vec<Argument> {
    fn from(call: CallArguments<Argument>) -> Self {
        call.arguments
    }
}

impl<Argument> Deref for CallArguments<Argument> {
    type Target = Vec<Argument>;

    fn deref(&self) -> &Vec<Argument> {
        &self.arguments
    }
}

impl<Argument> DerefMut for CallArguments<Argument> {
    fn deref_mut(&mut self) -> &mut Vec<Argument> {
        &mut self.arguments
    }
}

impl<'a, Argument> IntoIterator for &'a CallArguments<Argument> {
    type Item = &'a Argument;
    type IntoIter = std::slice::Iter<'a, Argument>;

    fn into_iter(self) -> Self::IntoIter {
        self.arguments.iter()
    }
}

impl<'a, Argument> IntoIterator for &'a mut CallArguments<Argument> {
    type Item = &'a mut Argument;
    type IntoIter = std::slice::IterMut<'a, Argument>;

    fn into_iter(self) -> Self::IntoIter {
        self.arguments.iter_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::CallArguments;
    use crate::core::ModulePath;
    use crate::expand::Expander;
    use crate::modules::ModuleSources;
    use crate::run::MacroInterpreter;
    use crate::scope::Scope;
    use crate::source::SourceMap;

    struct WriterFixture {
        enclosing: Scope,
        own: Scope,
    }

    impl WriterFixture {
        fn new() -> Self {
            let mut sources = SourceMap::default();
            let entry = sources.add("fixture.knv", "");
            let modules = ModuleSources::new(".".into(), ".".into());
            let expanded = Expander::new(&mut sources, modules, &MacroInterpreter)
                .expand(ModulePath::new("fixture"), entry)
                .expect("an empty module expands");
            let mut scopes = expanded.scopes;
            Self {
                enclosing: scopes.fresh(),
                own: scopes.fresh(),
            }
        }
    }

    #[test]
    fn the_writer_of_the_enclosing_form_passes_the_arguments_of_a_compiler_made_call() {
        let writers = WriterFixture::new();
        let made = CallArguments::<()>::from(Vec::new());
        let passing = made.passing_expansion(Some(writers.enclosing));
        assert_eq!(passing, Some(writers.enclosing));
    }

    #[test]
    fn the_writer_of_a_call_passes_its_arguments() {
        let writers = WriterFixture::new();
        let written = CallArguments::<()>::of_written_call(Vec::new(), Some(writers.own));
        let passing = written.passing_expansion(Some(writers.enclosing));
        assert_eq!(passing, Some(writers.own));
    }
}
