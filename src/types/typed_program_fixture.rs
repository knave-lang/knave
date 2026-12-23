use super::{
    TypedBlock, TypedBodyItem, TypedDefinition, TypedExpr, TypedExprKind, TypedProgram, TypedSource,
};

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
        self.function_body(function)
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

    fn function_body(&self, function: &str) -> &TypedBlock {
        self.program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter(|definition| self.program.bindings.get(definition.binding).name() == function)
            .find_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(&lambda.body),
                _ => None,
            })
            .expect("the source defines the function")
    }
}
