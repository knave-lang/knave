use super::template::ParsedTemplate;
use super::template_owners::TemplateOwners;

pub(super) struct OwnersFixture;

impl OwnersFixture {
    pub fn declared(text: &str, owners_by_argument: &[&[&str]]) -> String {
        let parsed = ParsedTemplate::parse(text).expect("a template");
        let owners: Vec<Vec<String>> = owners_by_argument
            .iter()
            .map(|owners| owners.iter().map(ToString::to_string).collect())
            .collect();
        TemplateOwners::new(parsed.pieces()).declare(&owners)
    }

    pub fn with_owner(text: &str) -> String {
        Self::declared(text, &[&["owner"]])
    }
}
