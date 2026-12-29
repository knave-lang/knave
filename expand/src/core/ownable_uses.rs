use super::body_shape::BodyShape;
use super::placeholder_scan::PlaceholderScan;
use super::template::ParsedTemplate;

pub struct OwnableUses {
    uses: Vec<(usize, bool)>,
}

impl OwnableUses {
    pub fn of(template: &ParsedTemplate) -> Self {
        let uses = PlaceholderScan::of(template.pieces())
            .into_iter()
            .map(|(argument, body)| (argument, body.shape != BodyShape::LetGuard))
            .collect();
        Self { uses }
    }

    pub fn of_argument(&self, position: usize) -> impl Iterator<Item = bool> {
        self.uses
            .iter()
            .filter(move |(argument, _)| *argument == position)
            .map(|(_, ownable)| *ownable)
    }
}

#[cfg(test)]
mod tests {
    use super::OwnableUses;
    use crate::core::ParsedTemplate;

    #[test]
    fn only_a_guard_that_holds_a_let_declares_no_owner() {
        let template = ParsedTemplate::parse(
            "loop {{ match {1} {{ 0 if {0} && let Some(x) = f({0}) => {0}, _ if {0} => 1 }} }}",
        )
        .expect("a template");
        let uses = OwnableUses::of(&template);
        assert_eq!(
            uses.of_argument(0).collect::<Vec<_>>(),
            [false, false, true, true]
        );
        assert_eq!(uses.of_argument(1).collect::<Vec<_>>(), [true]);
    }
}
