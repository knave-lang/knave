use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{ParsedTemplate, RustTemplate, TemplateExpression};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MethodArgument {
    pub receiver: usize,
    pub argument: usize,
}

#[derive(Default)]
pub struct TemplateStores {
    by_text: RefCell<FxHashMap<Rc<str>, Rc<[MethodArgument]>>>,
}

impl TemplateStores {
    pub fn of(&self, template: &RustTemplate) -> Vec<MethodArgument> {
        (template.texts())
            .flat_map(|text| self.remembered(text).to_vec())
            .collect()
    }

    fn remembered(&self, text: &Rc<str>) -> Rc<[MethodArgument]> {
        if let Some(known) = self.by_text.borrow().get(text) {
            return known.clone();
        }
        let read = Self::read(text);
        (self.by_text.borrow_mut()).insert(text.clone(), read.clone());
        read
    }

    fn read(text: &str) -> Rc<[MethodArgument]> {
        let mut found = Vec::new();
        if let Ok(parsed) = ParsedTemplate::parse(text)
            && let Ok(expression) = parsed.operation().expression()
        {
            Self::collect(expression, &mut found);
        }
        found.into()
    }

    fn collect(expression: &TemplateExpression<'_>, found: &mut Vec<MethodArgument>) {
        if let TemplateExpression::MethodCall(receiver, arguments) = expression
            && let Some(receiver) = receiver.placeholder()
        {
            let passed = (arguments.iter()).filter_map(TemplateExpression::placeholder);
            found.extend(passed.map(|argument| MethodArgument { receiver, argument }));
        }
        if !matches!(expression, TemplateExpression::Closure(_)) {
            for child in expression.children() {
                Self::collect(child, found);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MethodArgument, TemplateStores};

    struct TextFixture;

    impl TextFixture {
        fn passed(text: &str) -> Vec<[usize; 2]> {
            (TemplateStores::read(text).iter())
                .map(|MethodArgument { receiver, argument }| [*receiver, *argument])
                .collect()
        }
    }

    #[test]
    fn a_placeholder_passed_by_itself_to_a_method_of_another_is_read() {
        assert_eq!(TextFixture::passed("{0}.push({1})"), [[0, 1]]);
        assert_eq!(
            TextFixture::passed("{0}.insert({index 1}, {2})"),
            [[0, 1], [0, 2]]
        );
        assert_eq!(TextFixture::passed("{{ {1}.push(({0})); }}"), [[1, 0]]);
    }

    #[test]
    fn a_placeholder_that_a_template_only_reads_is_left_out() {
        for text in [
            "{0}.contains(&{1})",
            "{0}.retain(|item| *item != {1})",
            "{0}.retain(|item| {0}.contains({1}))",
            "{0}.iter().any({1})",
            "swap({0}, {1})",
        ] {
            assert!(TextFixture::passed(text).is_empty(), "{text}");
        }
    }
}
