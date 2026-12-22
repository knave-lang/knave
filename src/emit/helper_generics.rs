pub(super) struct HelperGenerics {
    pub declarations: Vec<String>,
    pub arguments: Vec<String>,
    pub where_clause: String,
}

impl HelperGenerics {
    const CLOSURE_TYPE: &'static str = "F";
    const UNUSED_CLOSURE_TYPE: &'static str = "F_";

    pub(super) fn closure_type(&self, bound: &str) -> &'static str {
        let is_used = (self.declarations.iter().map(String::as_str))
            .chain([bound, &self.where_clause])
            .flat_map(|text| text.split(|letter: char| !letter.is_alphanumeric() && letter != '_'))
            .any(|word| word == Self::CLOSURE_TYPE);
        if is_used {
            Self::UNUSED_CLOSURE_TYPE
        } else {
            Self::CLOSURE_TYPE
        }
    }

    pub(super) fn turbofish(&self) -> String {
        if self.arguments.is_empty() {
            String::new()
        } else {
            format!("::<{}, _>", self.arguments.join(", "))
        }
    }

    pub(super) fn after_lifetimes(&self, lifetimes: &[String]) -> String {
        if lifetimes.is_empty() && self.declarations.is_empty() {
            String::new()
        } else {
            format!("<{}>", [lifetimes, &self.declarations].concat().join(", "))
        }
    }
}
