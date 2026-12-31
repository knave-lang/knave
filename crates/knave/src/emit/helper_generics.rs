pub(super) struct HelperGenerics {
    declarations: Vec<String>,
    arguments: Vec<String>,
    where_clause: String,
}

impl HelperGenerics {
    const CLOSURE_TYPE: &'static str = "F";
    const UNUSED_CLOSURE_TYPE: &'static str = "F_";

    pub(super) fn new(
        declarations: Vec<String>,
        arguments: Vec<String>,
        where_clause: String,
    ) -> Self {
        Self {
            declarations,
            arguments,
            where_clause,
        }
    }

    pub(super) fn before_closure_type(&self, closure_type: &str, bound: &str) -> String {
        let closure = format!("{closure_type}: {bound}");
        format!(
            "<{}>",
            [&self.declarations[..], &[closure]].concat().join(", ")
        )
    }

    pub(super) fn where_clause(&self) -> &str {
        &self.where_clause
    }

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
