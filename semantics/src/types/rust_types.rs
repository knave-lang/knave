mod opaque_types;
mod rust_defined_types;

use std::collections::BTreeMap;
use std::rc::Rc;

use super::prelude_maps::PreludeMaps;
use super::template_spelling::TemplateSpelling;
use super::ty::Type;
use crate::core::{
    BindingId, ParameterMark, ParameterMarks, ParsedTemplate, PrintFormat, RustDrop, TemplateCode,
};

pub use opaque_types::OpaqueTypes;
pub use rust_defined_types::RustDefinedTypes;

pub struct RustType {
    pub template: Rc<ParsedTemplate>,
    pub clauses: Vec<(Type, Rc<ParsedTemplate>)>,
    pub params: Vec<Rc<str>>,
    pub marks: ParameterMarks,
    pub format: PrintFormat,
    pub drop: RustDrop,
}

impl RustType {
    pub const SLICE_TEMPLATE: &'static str = "[{0}]";
    pub const VECTOR_TEMPLATE: &'static str = "Vec<{0}>";
    pub const BOX_TEMPLATE: &'static str = "Box<{0}>";
    const PAIR_TEMPLATE: &'static str = "({0}, {1})";
    const UNINHABITED_TEMPLATE: &'static str = "std::convert::Infallible";
    const OPAQUE_PREFIX: &'static str = "impl ";

    #[cfg(test)]
    pub(in crate::types) fn vector() -> Self {
        Self::spelled(Self::VECTOR_TEMPLATE)
    }

    #[cfg(test)]
    pub(in crate::types) fn pair() -> Self {
        Self::spelled(Self::PAIR_TEMPLATE)
    }

    #[cfg(test)]
    pub(in crate::types) fn spelled(text: &str) -> Self {
        let template =
            ParsedTemplate::parse(text).unwrap_or_else(|_| panic!("a collection template parses"));
        Self {
            template: Rc::new(template),
            clauses: Vec::new(),
            params: Vec::new(),
            marks: ParameterMarks::default(),
            format: PrintFormat::default(),
            drop: RustDrop::default(),
        }
    }

    pub fn template_for(&self, argument: Option<&Type>) -> &Rc<ParsedTemplate> {
        argument
            .and_then(|argument| {
                self.clauses
                    .iter()
                    .find(|(target, _)| target == argument)
                    .map(|(_, template)| template)
            })
            .unwrap_or(&self.template)
    }

    pub fn is_opaque(&self) -> bool {
        self.template.text().starts_with(Self::OPAQUE_PREFIX)
    }

    pub fn may_store_a_borrow(&self) -> bool {
        self.drop == RustDrop::Unstated || self.names_a_borrow()
    }

    pub fn names_a_borrow(&self) -> bool {
        self.is_opaque()
            || (self.clauses.iter().map(|(_, template)| template))
                .chain([&self.template])
                .any(|template| TemplateCode::of(template).names_a_borrow())
    }

    pub fn is_uninhabited(&self) -> bool {
        self.has_template(Self::UNINHABITED_TEMPLATE)
    }

    pub fn has_template(&self, template: &str) -> bool {
        TemplateSpelling::of(&self.template).is(template)
    }

    pub fn leading_name(&self) -> &str {
        let text = self.template.text();
        let named = text.strip_prefix(Self::OPAQUE_PREFIX).unwrap_or(text);
        let end = named
            .find(|character: char| !character.is_alphanumeric() && character != '_')
            .unwrap_or(named.len());
        &named[..end]
    }
}

#[derive(Default)]
pub struct RustTypeTable {
    types: BTreeMap<BindingId, RustType>,
    maps: PreludeMaps,
}

impl RustTypeTable {
    pub fn add(&mut self, binding: BindingId, rust_type: RustType) {
        self.types.insert(binding, rust_type);
    }

    pub fn record_maps(&mut self, maps: PreludeMaps) {
        self.maps = maps;
    }

    pub fn get(&self, binding: BindingId) -> Option<&RustType> {
        self.types.get(&binding)
    }

    pub fn is_opaque(&self, binding: BindingId) -> bool {
        self.get(binding).is_some_and(RustType::is_opaque)
    }

    pub fn is_slice(&self, binding: BindingId) -> bool {
        self.has_template(binding, RustType::SLICE_TEMPLATE)
    }

    pub fn is_vector(&self, binding: BindingId) -> bool {
        self.has_template(binding, RustType::VECTOR_TEMPLATE)
    }

    pub fn is_box(&self, binding: BindingId) -> bool {
        self.has_template(binding, RustType::BOX_TEMPLATE)
    }

    pub fn parameter_may_be_unsized(&self, binding: BindingId, position: usize) -> bool {
        self.get(binding)
            .is_some_and(|rust_type| rust_type.marks.at(position) == Some(ParameterMark::Unsized))
    }

    pub fn maps(&self) -> &PreludeMaps {
        &self.maps
    }

    pub fn option_binding(&self) -> Option<BindingId> {
        self.binding_with_template("Option<{0}>")
    }

    pub fn iterator_binding(&self) -> Option<BindingId> {
        self.types
            .iter()
            .find(|(_, rust_type)| rust_type.marks.yielded_position().is_some())
            .map(|(binding, _)| *binding)
    }

    pub fn yielded_position(&self, binding: BindingId) -> Option<usize> {
        self.get(binding)?.marks.yielded_position()
    }

    pub fn pair_binding(&self) -> Option<BindingId> {
        self.binding_with_template(RustType::PAIR_TEMPLATE)
    }

    pub fn box_binding(&self) -> Option<BindingId> {
        self.binding_with_template(RustType::BOX_TEMPLATE)
    }

    pub fn binding_with_template(&self, template: &str) -> Option<BindingId> {
        self.types
            .iter()
            .find(|(_, rust_type)| rust_type.has_template(template))
            .map(|(binding, _)| *binding)
    }

    fn has_template(&self, binding: BindingId, template: &str) -> bool {
        self.get(binding)
            .is_some_and(|rust_type| rust_type.has_template(template))
    }
}

#[cfg(test)]
mod tests {
    use super::{RustType, RustTypeTable};
    use crate::core::{BindingId, ParameterMark, RustDrop};
    use crate::typed_fixtures::TypedProgramFixture;

    struct TableFixture;

    impl TableFixture {
        const BINDING: BindingId = BindingId::from_index(0);
        const TEMPLATE: &'static str = "impl Iterator<Item = {0}>";

        fn table_of(rust_type: RustType) -> RustTypeTable {
            let mut table = RustTypeTable::default();
            table.add(Self::BINDING, rust_type);
            table
        }

        fn dropping_nothing(text: &str) -> RustType {
            RustType {
                drop: RustDrop::Nothing,
                ..RustType::spelled(text)
            }
        }

        fn marked() -> RustType {
            let mut rust_type = RustType::spelled(Self::TEMPLATE);
            rust_type.marks.add(0, ParameterMark::Yielded);
            rust_type
        }
    }

    #[test]
    fn a_yielded_mark_makes_an_iterator() {
        let table = TableFixture::table_of(TableFixture::marked());
        assert_eq!(table.iterator_binding(), Some(TableFixture::BINDING));
        assert_eq!(table.yielded_position(TableFixture::BINDING), Some(0));
        assert!(!table.parameter_may_be_unsized(TableFixture::BINDING, 0));
    }

    #[test]
    fn a_template_that_spells_an_iterator_makes_none() {
        let table = TableFixture::table_of(RustType::spelled(TableFixture::TEMPLATE));
        assert_eq!(table.yielded_position(TableFixture::BINDING), None);
        assert_eq!(table.iterator_binding(), None);
    }

    #[test]
    fn a_type_that_drops_nothing_may_store_a_borrow_that_its_text_names() {
        for text in ["Cell<Option<&'_ i64>>", "Cell<Option<Ref<'_, i64>>>"] {
            assert!(
                TableFixture::dropping_nothing(text).may_store_a_borrow(),
                "{text}"
            );
        }
    }

    #[test]
    fn a_type_whose_text_names_no_borrow_may_store_one_unless_it_drops_nothing() {
        let text = "Cell<Option<&'static i64>>";
        assert!(RustType::spelled(text).may_store_a_borrow());
        assert!(!TableFixture::dropping_nothing(text).may_store_a_borrow());
    }

    #[test]
    fn the_prelude_iterator_is_the_iterator_beside_a_marked_program_type() {
        let fixture = TypedProgramFixture::new(
            r#"(deftype (lines (item yielded)) (rust "impl Iterator<Item = {0}>"))"#,
        );
        let program = fixture.program();
        let iterator = program.declarations.types().rust_types().iterator_binding();
        let name = iterator.map(|binding| program.bindings.get(binding).name());
        assert_eq!(name, Some("iterator"));
    }
}
