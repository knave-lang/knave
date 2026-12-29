use crate::core::Conversion;
use crate::types::fields::{AccessPath, AccessStep};

pub(super) struct PathTemplate;

impl PathTemplate {
    const PLACE: &'static str = "{0}";

    pub(super) fn text(path: &AccessPath<usize>) -> String {
        let item = path.keys().count() + 1;
        let mut place = Self::PLACE.to_string();
        for step in path.steps() {
            match step {
                AccessStep::Field(_, label) => place.push_str(&format!(".{}", label.rust_name())),
                AccessStep::Index(position) => place.push_str(&Self::index(*position)),
                AccessStep::MapKey(position) => {
                    let assignment = Self::assignment(item);
                    return format!("*{place}.get_mut({{{position}}}).unwrap(){assignment}");
                }
            }
        }
        format!("{place}{}", Self::assignment(item))
    }

    fn index(position: usize) -> String {
        format!("[{}]", Conversion::Index.placeholder(position))
    }

    fn assignment(item: usize) -> String {
        format!(" = {{{item}}}")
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
        fn field(name: &str) -> AccessStep<usize> {
            let label = FieldLabel {
                name: name.into(),
                span: Span::new(SourceId::new(0), 0..1),
                spelling: FieldSpelling::Keyword,
                written_in: WritingModule::default(),
            };
            AccessStep::Field(BindingId::from_index(1), label)
        }

        fn text(steps: Vec<AccessStep<usize>>) -> String {
            PathTemplate::text(&AccessPath::new(steps))
        }
    }

    #[test]
    fn a_field_step_writes_the_field_of_the_element() {
        let text = TemplateFixture::text(vec![
            AccessStep::Index(1),
            TemplateFixture::field("wheel-sizes"),
            AccessStep::Index(2),
        ]);
        assert_eq!(text, "{0}[{index 1}].wheel_sizes[{index 2}] = {3}");
    }

    #[test]
    fn a_map_key_writes_through_the_value_the_map_lends() {
        let text = TemplateFixture::text(vec![AccessStep::Index(1), AccessStep::MapKey(2)]);
        assert_eq!(text, "*{0}[{index 1}].get_mut({2}).unwrap() = {3}");
    }
}
