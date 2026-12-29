use std::cell::OnceCell;
use std::rc::Rc;

use self::binary_operation::BinaryOperation;
use super::argument_role::ArgumentRole;
use super::format_arguments::FormatArguments;
use super::receiver_role::ReceiverRole;
use crate::core::{ParsedTemplate, PieceLiterals, PlaceholderOrder};
use crate::types::{OwnedPlace, TypedArgument};

mod binary_operation;
pub(super) mod call_layout;
pub(super) mod filling;
pub(super) mod inlining;
pub(super) mod judged_templates;
pub(super) mod known_call_layouts;
pub(super) mod plan_templates;
pub(super) mod type_names;

pub struct Template {
    parsed: ParsedTemplate,
    formatted: OnceCell<Rc<[usize]>>,
}

impl Template {
    pub fn new(text: &str) -> Self {
        Self::unjudged(
            ParsedTemplate::parse(text).expect("the expansion stage checked the template"),
        )
    }

    fn unjudged(parsed: ParsedTemplate) -> Self {
        Self {
            parsed,
            formatted: OnceCell::new(),
        }
    }

    pub fn is_path(&self) -> bool {
        self.parsed.is_path()
    }

    pub fn is_binary_operation(&self) -> bool {
        BinaryOperation::of(self.parsed.pieces()).is_some()
    }

    pub fn binder_names(&self) -> Vec<&str> {
        self.parsed.binder_names()
    }

    pub fn with_literals(self, literals: &impl PieceLiterals) -> Self {
        let writes_a_literal =
            (self.parsed.pieces().iter()).any(|piece| literals.literal(piece).is_some());
        if writes_a_literal {
            Self::unjudged(self.parsed.with_literals(literals))
        } else {
            self
        }
    }

    pub fn binds_arguments(&self, places: &[bool]) -> bool {
        PlaceholderOrder::of(&self.parsed).repeats_or_reorders_arguments()
            && !places.iter().any(|place| *place)
    }

    pub(super) fn role_of(&self, position: usize, argument: &TypedArgument) -> ArgumentRole {
        if let Some(role) = self.written_role(position) {
            role
        } else if self.parsed.indexes(position) {
            ArgumentRole::IndexReceiver
        } else if self.parsed.dereferences(position) && OwnedPlace::of(argument).is_some() {
            ArgumentRole::MutPlace
        } else if self.parsed.borrows(position) {
            ArgumentRole::Borrowed
        } else {
            ArgumentRole::Ordinary
        }
    }

    fn written_role(&self, argument: usize) -> Option<ArgumentRole> {
        if !self.formatted().contains(&argument) {
            return ReceiverRole::of(&self.parsed).at(argument);
        }
        Some(if self.parsed.borrows(argument) {
            ArgumentRole::Formatted
        } else {
            ArgumentRole::Coerced
        })
    }

    fn formatted(&self) -> &[usize] {
        self.formatted.get_or_init(|| {
            FormatArguments::new(self.parsed.pieces())
                .formatted()
                .into()
        })
    }

    #[cfg(test)]
    pub fn text(&self) -> &str {
        self.parsed.text()
    }
}

#[cfg(test)]
mod tests {
    use super::Template;
    use crate::core::{BinderRenames, Piece, PieceLiterals, PrintFormat};

    struct DebugFormats;

    impl PieceLiterals for DebugFormats {
        fn literal(&self, piece: &Piece) -> Option<String> {
            matches!(piece, Piece::FormatPlaceholder { .. })
                .then(|| PrintFormat::Debug.placeholder().to_string())
        }
    }

    #[test]
    fn a_resolved_format_placeholder_is_literal_text() {
        let template = Template::new("println!(\"{{format 0}} {format 0}\", {0})");
        assert_eq!(
            template.with_literals(&DebugFormats).text(),
            "println!(\"{{format 0}} {{:?}}\", {0})"
        );
    }

    #[test]
    fn renames_each_binder_use() {
        let template =
            Template::new("{0}.sort_by(|{!left}, {!right}| {1}({!left}, {!right}).cmp(&0))");
        let renames = [
            ("left".to_string(), "left_2".to_string()),
            ("right".to_string(), "right".to_string()),
        ];
        assert_eq!(
            template.with_literals(&BinderRenames::new(&renames)).text(),
            "{0}.sort_by(|left_2, right| {1}(left_2, right).cmp(&0))"
        );
    }

    #[test]
    fn a_repeated_placeholder_binds_its_arguments() {
        assert!(Template::new("{0} * {0}").binds_arguments(&[false]));
    }

    #[test]
    fn a_mutable_place_is_never_bound() {
        assert!(!Template::new("{0} = {0} + 1").binds_arguments(&[true]));
    }
}
