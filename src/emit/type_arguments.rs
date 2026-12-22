use super::fragment::Code;
use crate::types::Type;

#[derive(Clone, Default)]
pub struct TypeArguments {
    arguments: Vec<TypeArgument>,
}

#[derive(Clone)]
struct TypeArgument {
    parameter: String,
    ty: Type,
    rust: Code,
    shown: Option<Code>,
}

impl TypeArguments {
    pub fn new(bindings: Vec<(String, Type)>, spelling: impl Fn(&Type) -> String) -> Self {
        let arguments = bindings
            .into_iter()
            .map(|(parameter, ty)| TypeArgument {
                parameter,
                rust: Code::atom(spelling(&ty)),
                ty,
                shown: None,
            })
            .collect();
        Self { arguments }
    }

    pub fn rust(&self, parameter: &str) -> Option<&Code> {
        self.argument(parameter).map(|argument| &argument.rust)
    }

    pub fn shown(&self, parameter: &str) -> Option<&Code> {
        self.argument(parameter)?.shown.as_ref()
    }

    pub fn with_shown(mut self, parameter: &str, name: impl Fn(&Type, &Code) -> Code) -> Self {
        for argument in &mut self.arguments {
            if argument.parameter == parameter {
                argument.shown = Some(name(&argument.ty, &argument.rust));
            }
        }
        self
    }

    fn argument(&self, parameter: &str) -> Option<&TypeArgument> {
        self.arguments
            .iter()
            .find(|argument| argument.parameter == parameter)
    }
}
