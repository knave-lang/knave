#[derive(Default)]
pub struct ImplementorList {
    pub entries: Vec<String>,
    pub groups: Vec<ImplementorGroup>,
}

pub struct ImplementorGroup {
    pub constructor: String,
    pub parameter: String,
    pub arguments: Vec<String>,
}

impl ImplementorList {
    pub fn notes(&self, trait_name: &str) -> Vec<String> {
        let entries = self.entries.join(", ");
        let listed =
            (!entries.is_empty()).then(|| format!("`{trait_name}` is implemented for: {entries}"));
        let grouped = (self.groups.iter()).map(|group| group.note(trait_name));
        listed.into_iter().chain(grouped).collect()
    }
}

impl ImplementorGroup {
    fn note(&self, trait_name: &str) -> String {
        format!(
            "`{trait_name}` is implemented for `({} {})` for each `{}` in: {}",
            self.constructor,
            self.parameter,
            self.parameter,
            self.arguments.join(", ")
        )
    }
}
