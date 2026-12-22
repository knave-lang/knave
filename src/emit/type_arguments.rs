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
}

impl TypeArguments {
    pub fn new(bindings: Vec<(String, Type)>, spelling: impl Fn(&Type) -> String) -> Self {
        let arguments = bindings
            .into_iter()
            .map(|(parameter, ty)| TypeArgument {
                parameter,
                rust: Code::atom(spelling(&ty)),
                ty,
            })
            .collect();
        Self { arguments }
    }

    pub fn rust(&self, parameter: &str) -> Option<&Code> {
        self.argument(parameter).map(|argument| &argument.rust)
    }

    pub fn typed(&self, parameter: &str) -> Option<(&Type, &Code)> {
        self.argument(parameter)
            .map(|argument| (&argument.ty, &argument.rust))
    }

    fn argument(&self, parameter: &str) -> Option<&TypeArgument> {
        self.arguments
            .iter()
            .find(|argument| argument.parameter == parameter)
    }
}
