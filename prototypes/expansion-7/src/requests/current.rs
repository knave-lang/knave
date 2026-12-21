use super::Request;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExpansionContext {
    pub module: Option<String>,
    pub macro_depth: usize,
}

impl ExpansionContext {
    pub fn in_module(&self, module: &str) -> Self {
        Self {
            module: Some(module.to_string()),
            ..self.clone()
        }
    }

    pub fn one_macro_deeper(&self) -> Self {
        Self {
            macro_depth: self.macro_depth + 1,
            ..self.clone()
        }
    }
}

pub struct Current;

impl Request for Current {
    type Answer<'a> = &'a ExpansionContext;
}
