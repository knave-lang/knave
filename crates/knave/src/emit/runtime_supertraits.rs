pub struct RuntimeSupertraits;

impl RuntimeSupertraits {
    const TABLE: [(&'static str, &'static [&'static str]); 4] = [
        ("crate::rt::Number", &["Copy", "PartialOrd", "PartialEq"]),
        (
            "crate::rt::Signed",
            &["crate::rt::Number", "Copy", "PartialOrd", "PartialEq"],
        ),
        (
            "crate::rt::Float",
            &[
                "crate::rt::Signed",
                "crate::rt::Number",
                "Copy",
                "PartialOrd",
                "PartialEq",
            ],
        ),
        (
            "crate::rt::Integer",
            &["crate::rt::Number", "Copy", "PartialOrd", "PartialEq"],
        ),
    ];

    pub fn cover(path: &str, bounds: &[String]) -> bool {
        bounds
            .iter()
            .any(|bound| bound == path || Self::of(bound).contains(&path))
    }

    pub fn of(path: &str) -> &'static [&'static str] {
        Self::TABLE
            .iter()
            .find(|(runtime_trait, _)| *runtime_trait == path)
            .map_or(&[], |(_, supertraits)| *supertraits)
    }
}
