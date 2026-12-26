#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ComponentMethod {
    Insert,
    Push,
    UnwrapOr,
}

impl ComponentMethod {
    const OPENINGS: [(&'static str, Self); 3] = [
        ("{0}.insert(", Self::Insert),
        ("{0}.push(", Self::Push),
        ("{0}.unwrap_or(", Self::UnwrapOr),
    ];

    pub(super) fn of_template(template: &str) -> Option<Self> {
        (Self::OPENINGS.into_iter())
            .find(|(opening, _)| template.starts_with(opening))
            .map(|(_, method)| method)
    }
}

#[cfg(test)]
mod tests {
    use super::ComponentMethod;

    #[test]
    fn a_method_that_stores_an_argument_is_known_by_its_opening() {
        for (template, method) in [
            ("{0}.insert({1}, {2})", Some(ComponentMethod::Insert)),
            ("{0}.push({1})", Some(ComponentMethod::Push)),
            ("{0}.unwrap_or({1})", Some(ComponentMethod::UnwrapOr)),
            ("{1}.push({0})", None),
            ("{0}.max({1})", None),
        ] {
            assert_eq!(ComponentMethod::of_template(template), method, "{template}");
        }
    }
}
