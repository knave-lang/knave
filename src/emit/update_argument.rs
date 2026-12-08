use super::fragment::Code;

pub(super) struct UpdateArgument {
    pub name: Option<String>,
    pub code: Code,
}

impl UpdateArgument {
    pub(super) fn usage(&self) -> Code {
        match &self.name {
            Some(name) => Code::atom(name.clone()),
            None => self.code.clone(),
        }
    }
}
