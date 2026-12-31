use super::TypedSource;
use crate::types::{TypedBodyItem, TypedDefinition, TypedExpr, TypedLambda, TypedProgram};

pub struct TypedProgramFixture {
    program: TypedProgram,
}

impl TypedProgramFixture {
    pub fn new(source: &str) -> Self {
        Self {
            program: TypedSource::expand(source).typed(),
        }
    }

    pub fn program(&self) -> &TypedProgram {
        &self.program
    }

    pub fn program_mut(&mut self) -> &mut TypedProgram {
        &mut self.program
    }

    pub fn last_let_value(&self, function: &str) -> &TypedExpr {
        self.lambda(function)
            .body
            .items
            .iter()
            .rev()
            .find_map(|item| match item {
                TypedBodyItem::Let(_, value) => Some(value),
                TypedBodyItem::Expr(_) => None,
            })
            .expect("the function binds a local")
    }

    pub fn definition_value(&self, name: &str) -> &TypedExpr {
        &self.definition(name).value
    }

    pub fn definition(&self, name: &str) -> &TypedDefinition {
        self.program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .find(|definition| self.program.bindings.get(definition.binding).name() == name)
            .expect("the source defines the name")
    }

    pub fn lambda(&self, function: &str) -> &TypedLambda {
        self.program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter(|definition| self.program.bindings.get(definition.binding).name() == function)
            .find_map(|definition| definition.value.lambda_value())
            .expect("the source defines the function")
    }
}
