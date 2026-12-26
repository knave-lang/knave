use super::component_method::ComponentMethod;
use super::generic_positions::GenericPositions;
use super::template_reading::TemplateReading;
use super::vector_items::VectorItems;
use super::whole_generics::WholeGenerics;
use crate::core::{BinaryOperator, ParsedTemplate, Piece, TemplateExpression, UnaryOperator};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TemplateLink {
    Whole(usize),
    Part(usize),
}

impl TemplateLink {
    fn parts_of(links: &[Self]) -> Vec<Self> {
        (links.iter())
            .map(|link| Self::Part(link.generic()))
            .collect()
    }

    fn generic(self) -> usize {
        match self {
            Self::Whole(generic) | Self::Part(generic) => generic,
        }
    }

    fn whole(self) -> Option<usize> {
        match self {
            Self::Whole(generic) => Some(generic),
            Self::Part(_) => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct TemplateLinks {
    parameters: Vec<Vec<TemplateLink>>,
    result: Vec<TemplateLink>,
}

impl TemplateLinks {
    const HOLDER: usize = 0;
    const NEVER_RETURNING_MACRO: &'static str = "panic";

    pub(super) fn of(template: &str, count: usize) -> Option<Self> {
        let reading = TemplateReading::of(template);
        let parsed = ParsedTemplate::parse(template).ok()?;
        let operation = parsed.operation();
        let expression = operation.expression().ok()?.unwrapped();
        let mut links = Self::unlinked(count);
        links.result = match reading {
            TemplateReading::Operands | TemplateReading::ResolvedOperand => {
                links.operate(expression)
            }
            TemplateReading::ReceiverAndComponents => links.call_method(&parsed, expression),
            TemplateReading::IndexedComponents => links.index(expression),
            TemplateReading::Components => links.build(template, expression),
            TemplateReading::Unknown | TemplateReading::ResolvedReceiver(_) => return None,
        };
        Some(links)
    }

    fn unlinked(count: usize) -> Self {
        Self {
            parameters: (0..count)
                .map(|position| vec![TemplateLink::Whole(position)])
                .collect(),
            result: Vec::new(),
        }
    }

    fn operate(&mut self, expression: &TemplateExpression) -> Vec<TemplateLink> {
        match expression {
            TemplateExpression::Unary(_, operand) => self.placed(operand),
            TemplateExpression::Binary(operator, left, right) => {
                let operands = self.join(&[left.placeholder(), right.placeholder()]);
                Self::computed_by(*operator, &operands)
            }
            TemplateExpression::Macro(path) if path[..] == [Self::NEVER_RETURNING_MACRO] => {
                vec![TemplateLink::Whole(self.parameters.len())]
            }
            _ => Vec::new(),
        }
    }

    fn computed_by(operator: BinaryOperator, operands: &[TemplateLink]) -> Vec<TemplateLink> {
        if operator.gives_a_boolean() {
            Vec::new()
        } else if operator.makes_a_range() {
            TemplateLink::parts_of(operands)
        } else {
            operands.to_vec()
        }
    }

    fn call_method(
        &mut self,
        parsed: &ParsedTemplate,
        call: &TemplateExpression,
    ) -> Vec<TemplateLink> {
        let items = Self::method_items(parsed, call);
        let held = TemplateLink::parts_of(&items);
        self.parameters[Self::HOLDER].clone_from(&held);
        match ComponentMethod::of_template(parsed.text()) {
            Some(ComponentMethod::UnwrapOr) => items,
            Some(ComponentMethod::Insert) => held.last().copied().into_iter().collect(),
            Some(ComponentMethod::Push) | None => Vec::new(),
        }
    }

    fn method_items(parsed: &ParsedTemplate, call: &TemplateExpression) -> Vec<TemplateLink> {
        let TemplateExpression::MethodCall(_, arguments) = call else {
            return Vec::new();
        };
        let is_converted = |position: &usize| {
            Piece::conversions_in(parsed.pieces()).any(|(converted, _)| converted == *position)
        };
        (arguments.iter())
            .filter_map(TemplateExpression::placeholder)
            .filter(|position| !is_converted(position))
            .map(TemplateLink::Whole)
            .collect()
    }

    fn index(&mut self, expression: &TemplateExpression) -> Vec<TemplateLink> {
        if let TemplateExpression::Assignment(_, _, value) = expression {
            self.parameters[Self::HOLDER] = TemplateLink::parts_of(&self.placed(value));
            return Vec::new();
        }
        self.parameters[Self::HOLDER] = vec![TemplateLink::Part(Self::HOLDER)];
        vec![TemplateLink::Whole(Self::HOLDER)]
    }

    fn build(&mut self, template: &str, expression: &TemplateExpression) -> Vec<TemplateLink> {
        match expression.unwrapped() {
            TemplateExpression::Reference { value, .. } => self.build(template, value),
            TemplateExpression::Tuple(items) | TemplateExpression::Call(_, items) => {
                let items: Vec<_> = items.iter().flat_map(|item| self.placed(item)).collect();
                TemplateLink::parts_of(&items)
            }
            TemplateExpression::Array(items) => {
                let items: Vec<_> = items.iter().map(TemplateExpression::placeholder).collect();
                TemplateLink::parts_of(&self.join(&items))
            }
            TemplateExpression::Macro(_) => {
                let items = VectorItems::of_template(template).unwrap_or_default();
                let items: Vec<_> = items.into_iter().map(Some).collect();
                TemplateLink::parts_of(&self.join(&items))
            }
            TemplateExpression::Assignment(_, place, value) => {
                self.store(place, value);
                Vec::new()
            }
            other => self.placed(other),
        }
    }

    fn store(&mut self, place: &TemplateExpression, value: &TemplateExpression) {
        let stored = self.placed(value);
        match Self::whole_place(place) {
            Some(position) => self.parameters[position] = stored,
            None => self.parameters[Self::HOLDER] = TemplateLink::parts_of(&stored),
        }
    }

    fn whole_place(place: &TemplateExpression) -> Option<usize> {
        match place.unwrapped() {
            TemplateExpression::Unary(UnaryOperator::Dereference, reference) => {
                reference.placeholder()
            }
            place => place.placeholder(),
        }
    }

    fn join(&mut self, items: &[Option<usize>]) -> Vec<TemplateLink> {
        let positions: Vec<usize> = items.iter().copied().flatten().collect();
        let shared: Vec<_> = (positions.first().copied())
            .map(TemplateLink::Whole)
            .into_iter()
            .collect();
        for position in positions {
            self.parameters[position].clone_from(&shared);
        }
        shared
    }

    fn placed(&self, item: &TemplateExpression) -> Vec<TemplateLink> {
        (item.placeholder())
            .map(|position| self.parameters[position].clone())
            .unwrap_or_default()
    }

    pub(super) fn positions(&self) -> GenericPositions {
        let generics =
            |links: &Vec<TemplateLink>| links.iter().map(|link| link.generic()).collect();
        GenericPositions::new(
            self.parameters.iter().map(generics).collect(),
            generics(&self.result),
        )
    }

    pub(super) fn whole_generics(&self) -> WholeGenerics {
        let whole = |links: &Vec<TemplateLink>| links.iter().find_map(|link| link.whole());
        WholeGenerics::new(
            self.parameters.iter().map(whole).collect(),
            whole(&self.result),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateLink::{self, Part, Whole};
    use super::TemplateLinks;

    struct LinksFixture;

    impl LinksFixture {
        fn assert_links<const COUNT: usize>(
            template: &str,
            parameters: [&[TemplateLink]; COUNT],
            result: &[TemplateLink],
        ) {
            let expected = TemplateLinks {
                parameters: parameters.map(<[TemplateLink]>::to_vec).to_vec(),
                result: result.to_vec(),
            };
            assert_eq!(
                TemplateLinks::of(template, COUNT),
                Some(expected),
                "{template}"
            );
        }
    }

    #[test]
    fn a_text_that_hides_its_types_has_no_links() {
        for template in ["{0}.max({1})", "{{ {0}; {1} }}", "Default::default()"] {
            assert_eq!(TemplateLinks::of(template, 2), None, "{template}");
        }
    }

    #[test]
    fn a_placeholder_gives_its_type_to_the_result() {
        for template in ["{0}", "({0})", "&{0}", "-{0}"] {
            LinksFixture::assert_links(template, [&[Whole(0)]], &[Whole(0)]);
        }
    }

    #[test]
    fn both_operands_share_the_type_of_an_operation() {
        let shared: &[TemplateLink] = &[Whole(0)];
        LinksFixture::assert_links("{0} * {1}", [shared, shared], shared);
        LinksFixture::assert_links("{0} < {1}", [shared, shared], &[]);
        LinksFixture::assert_links("{0}..{1}", [shared, shared], &[Part(0)]);
        LinksFixture::assert_links("{0} * {0}", [shared], shared);
        LinksFixture::assert_links("{1} - {0}", [&[Whole(1)], &[Whole(1)]], &[Whole(1)]);
    }

    #[test]
    fn a_built_value_holds_the_types_of_its_items() {
        let shared: &[TemplateLink] = &[Whole(0)];
        LinksFixture::assert_links("vec![{0}, {1}]", [shared, shared], &[Part(0)]);
        LinksFixture::assert_links("[{0}, {1}]", [shared, shared], &[Part(0)]);
        LinksFixture::assert_links("vec![{0}; 2]", [shared], &[Part(0)]);
        LinksFixture::assert_links("Box::new({0})", [shared], &[Part(0)]);
        LinksFixture::assert_links("({0}, {1})", [shared, &[Whole(1)]], &[Part(0), Part(1)]);
    }

    #[test]
    fn a_stored_value_gives_its_type_to_its_place() {
        LinksFixture::assert_links("{0} = {1}", [&[Whole(1)], &[Whole(1)]], &[]);
        LinksFixture::assert_links("*{0} = {1}", [&[Whole(1)], &[Whole(1)]], &[]);
        LinksFixture::assert_links("{0}.push({1})", [&[Part(1)], &[Whole(1)]], &[]);
        LinksFixture::assert_links(
            "{0}[{index 1}] = {2}",
            [&[Part(2)], &[Whole(1)], &[Whole(2)]],
            &[],
        );
    }

    #[test]
    fn a_method_result_comes_from_the_argument_that_the_receiver_holds() {
        LinksFixture::assert_links("{0}.unwrap_or({1})", [&[Part(1)], &[Whole(1)]], &[Whole(1)]);
        LinksFixture::assert_links(
            "{0}.insert({1}, {2})",
            [&[Part(1), Part(2)], &[Whole(1)], &[Whole(2)]],
            &[Part(2)],
        );
        LinksFixture::assert_links(
            "{0}.insert({index 1}, {2})",
            [&[Part(2)], &[Whole(1)], &[Whole(2)]],
            &[Part(2)],
        );
    }

    #[test]
    fn an_index_reads_a_part_of_its_collection() {
        LinksFixture::assert_links("&{0}[{index 1}]", [&[Part(0)], &[Whole(1)]], &[Whole(0)]);
    }

    #[test]
    fn a_panic_has_a_type_of_its_own() {
        LinksFixture::assert_links("panic!(\"{{}}\", {0})", [&[Whole(0)]], &[Whole(1)]);
        LinksFixture::assert_links("println!(\"{{}}\", {0})", [&[Whole(0)]], &[]);
    }
}
