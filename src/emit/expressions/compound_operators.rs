pub(super) struct CompoundOperators;

impl CompoundOperators {
    const ALL: [&'static str; 5] = ["+", "-", "*", "/", "%"];

    pub(super) fn written_by(template: &str) -> Option<&'static str> {
        Self::ALL
            .into_iter()
            .find(|operator| template == format!("{{0}} {operator} {{1}}"))
    }
}
