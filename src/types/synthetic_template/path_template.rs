use crate::core::Conversion;
use crate::types::fields::{AccessPath, AccessStep};

pub(super) struct PathTemplate;

impl PathTemplate {
    const PLACE: &'static str = "{0}";
    const FIRST_KEY: usize = 1;

    pub(super) fn text(path: &AccessPath) -> String {
        let mut position = Self::FIRST_KEY;
        let mut place = Self::PLACE.to_string();
        for step in path.steps() {
            match step {
                AccessStep::Field(_, label) => place.push_str(&format!(".{}", label.rust_name())),
                AccessStep::Index => {
                    place.push_str(&Self::index(position));
                    position += 1;
                }
                AccessStep::MapKey => {
                    return format!("*{place}{}", Self::map_assignment(position));
                }
            }
        }
        format!("{place}{}", Self::assignment(position))
    }

    pub(super) fn writes(text: &str) -> bool {
        let place = text.strip_prefix('*').unwrap_or(text);
        place
            .strip_prefix(Self::PLACE)
            .is_some_and(|steps| Self::writes_from(steps, Self::FIRST_KEY))
    }

    fn writes_from(steps: &str, position: usize) -> bool {
        if let Some(later) = steps.strip_prefix(&Self::index(position)) {
            return Self::writes_from(later, position + 1);
        }
        if let Some(later) = Self::after_field(steps) {
            return Self::writes_from(later, position);
        }
        steps == Self::assignment(position) || steps == Self::map_assignment(position)
    }

    fn after_field(steps: &str) -> Option<&str> {
        let named = steps.strip_prefix('.')?;
        let later = named.trim_start_matches(Self::is_of_a_name);
        (later.len() < named.len() && !later.starts_with('(')).then_some(later)
    }

    fn is_of_a_name(character: char) -> bool {
        character.is_alphanumeric() || matches!(character, '_' | '#')
    }

    fn index(position: usize) -> String {
        format!("[{}]", Conversion::Index.placeholder(position))
    }

    fn assignment(item: usize) -> String {
        format!(" = {{{item}}}")
    }

    fn map_assignment(key: usize) -> String {
        format!(".get_mut({{{key}}}).unwrap(){}", Self::assignment(key + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::PathTemplate;
    use crate::core::{BindingId, FieldLabel, FieldSpelling, WritingModule};
    use crate::source::{SourceId, Span};
    use crate::types::fields::{AccessPath, AccessStep};

    struct TemplateFixture;

    impl TemplateFixture {
        fn field(name: &str) -> AccessStep {
            let label = FieldLabel {
                name: name.into(),
                span: Span::new(SourceId::new(0), 0..1),
                spelling: FieldSpelling::Keyword,
                written_in: WritingModule::default(),
            };
            AccessStep::Field(BindingId::from_index(1), label)
        }

        fn text(steps: Vec<AccessStep>) -> String {
            PathTemplate::text(&AccessPath::new(steps))
        }
    }

    #[test]
    fn a_field_step_writes_the_field_of_the_element() {
        let text = TemplateFixture::text(vec![
            AccessStep::Index,
            TemplateFixture::field("wheel-sizes"),
            AccessStep::Index,
        ]);
        assert_eq!(text, "{0}[{index 1}].wheel_sizes[{index 2}] = {3}");
    }

    #[test]
    fn a_map_key_writes_through_the_value_the_map_lends() {
        let text = TemplateFixture::text(vec![AccessStep::Index, AccessStep::MapKey]);
        assert_eq!(text, "*{0}[{index 1}].get_mut({2}).unwrap() = {3}");
    }

    #[test]
    fn a_built_template_is_recognized() {
        let field = || TemplateFixture::field("type");
        for steps in [
            vec![AccessStep::Index],
            vec![AccessStep::Index, field()],
            vec![AccessStep::Index, field(), AccessStep::Index],
            vec![AccessStep::Index, field(), AccessStep::MapKey],
        ] {
            let text = TemplateFixture::text(steps);
            assert!(PathTemplate::writes(&text), "{text}");
        }
    }

    #[test]
    fn another_template_is_not_recognized() {
        for text in [
            "&{0}[{index 1}]",
            "{0}[{index 2}] = {3}",
            "{0}.resize({index 1})",
            "{0}[{index 1}]. = {2}",
            "{0}[{index 1}] += {2}",
        ] {
            assert!(!PathTemplate::writes(text), "{text}");
        }
    }
}
