use super::fragment::{Code, Fragment};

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

    pub(super) fn called_with(&self, argument: &str) -> Code {
        let mut call = self.usage();
        call.fragments.push(Fragment::Text(format!("({argument})")));
        call
    }
}
