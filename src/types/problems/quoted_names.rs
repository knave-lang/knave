pub(in crate::types) struct QuotedNames {
    quoted: Vec<String>,
}

impl QuotedNames {
    pub(in crate::types) fn new(names: &[impl AsRef<str>]) -> Self {
        Self {
            quoted: (names.iter())
                .map(|name| format!("`{}`", name.as_ref()))
                .collect(),
        }
    }

    pub(in crate::types) fn joined_by(&self, last_joiner: &str) -> String {
        match self.quoted.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, others)) => format!("{} {last_joiner} {last}", others.join(", ")),
            None => String::new(),
        }
    }
}
