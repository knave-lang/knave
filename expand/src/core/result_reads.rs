use std::collections::BTreeSet;

use super::bound_names::BoundNames;
use super::closed_ranges::ClosedRanges;
use super::template::ParsedTemplate;
use super::template_expression::{TemplateArm, TemplateExpression};
use super::template_lexemes::TemplateLexemes;

pub struct ResultReads {
    arguments: BTreeSet<usize>,
}

impl ResultReads {
    pub fn of(template: &ParsedTemplate) -> Self {
        let lexemes = ClosedRanges::of(TemplateLexemes::of(template.pieces()).as_slice());
        let arguments = TemplateExpression::parse(&lexemes)
            .map(|result| ValueReader::default().value(&result))
            .unwrap_or_default();
        Self { arguments }
    }

    pub fn include(&self, argument: usize) -> bool {
        self.arguments.contains(&argument)
    }
}

#[derive(Default)]
struct ValueReader<'t> {
    names: BoundNames<'t>,
}

impl<'t> ValueReader<'t> {
    fn value(&mut self, expression: &TemplateExpression<'t>) -> BTreeSet<usize> {
        match expression {
            TemplateExpression::Placeholder(argument) => BTreeSet::from([*argument]),
            TemplateExpression::Path(segments) => self.path(segments),
            TemplateExpression::Block(items) => self.scoped(|reader| reader.last_of(items)),
            TemplateExpression::If(condition, then, otherwise) => {
                self.value(condition);
                self.union(std::iter::once(then).chain(otherwise).map(AsRef::as_ref))
            }
            TemplateExpression::Match(scrutinee, arms) => self.matched(scrutinee, arms),
            TemplateExpression::Closure(names, body) => self.closure(names, body),
            _ => self.statement_or_operation(expression),
        }
    }

    fn statement_or_operation(&mut self, expression: &TemplateExpression<'t>) -> BTreeSet<usize> {
        match expression {
            TemplateExpression::Let(name, value) => {
                let reads = self.value(value);
                self.bind(*name, reads);
                BTreeSet::new()
            }
            TemplateExpression::Assignment(_, place, value) => {
                let reads = self.value(value);
                self.assign(place, reads);
                BTreeSet::new()
            }
            TemplateExpression::Macro(_, arguments) => self.union(arguments.iter().flatten()),
            _ => self.union(expression.children()),
        }
    }

    fn path(&self, segments: &[&str]) -> BTreeSet<usize> {
        match segments {
            [name] => self.names.reads_of(name),
            _ => BTreeSet::new(),
        }
    }

    fn scoped(&mut self, read: impl FnOnce(&mut Self) -> BTreeSet<usize>) -> BTreeSet<usize> {
        let outer = self.names.count();
        let reads = read(self);
        self.names.forget_after(outer);
        reads
    }

    fn last_of(&mut self, items: &[TemplateExpression<'t>]) -> BTreeSet<usize> {
        items
            .iter()
            .map(|item| self.value(item))
            .last()
            .unwrap_or_default()
    }

    fn union<'e>(
        &mut self,
        expressions: impl IntoIterator<Item = &'e TemplateExpression<'t>>,
    ) -> BTreeSet<usize>
    where
        't: 'e,
    {
        expressions
            .into_iter()
            .flat_map(|expression| self.value(expression))
            .collect()
    }

    fn matched(
        &mut self,
        scrutinee: &TemplateExpression<'t>,
        arms: &[TemplateArm<'t>],
    ) -> BTreeSet<usize> {
        let matched = self.value(scrutinee);
        arms.iter()
            .flat_map(|arm| {
                self.scoped(|reader| {
                    reader.bind(arm.name, matched.clone());
                    reader.union(&arm.guard);
                    reader.value(&arm.body)
                })
            })
            .collect()
    }

    fn closure(&mut self, names: &[&'t str], body: &TemplateExpression<'t>) -> BTreeSet<usize> {
        self.scoped(|reader| {
            for name in names {
                reader.names.bind(name, BTreeSet::new());
            }
            reader.captured(body)
        })
    }

    fn captured(&mut self, body: &TemplateExpression<'t>) -> BTreeSet<usize> {
        let mut reads = self.value(body);
        for part in body.children() {
            reads.extend(self.captured(part));
        }
        reads
    }

    fn bind(&mut self, name: Option<&'t str>, reads: BTreeSet<usize>) {
        if let Some(name) = name {
            self.names.bind(name, reads);
        }
    }

    fn assign(&mut self, place: &TemplateExpression<'t>, reads: BTreeSet<usize>) {
        match place {
            TemplateExpression::Path(segments) if let [name] = segments[..] => {
                self.names.assign(name, reads);
            }
            TemplateExpression::Unary(_, owner)
            | TemplateExpression::Field(owner)
            | TemplateExpression::Group(owner)
            | TemplateExpression::Index(owner, _) => self.assign(owner, reads),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ResultReads;
    use crate::core::ParsedTemplate;

    struct ReadsFixture;

    impl ReadsFixture {
        const ARGUMENTS: usize = 3;

        fn assert_reads(cases: &[(&str, &[usize])]) {
            for (text, expected) in cases {
                let template = ParsedTemplate::parse(text).expect("a template");
                let reads = ResultReads::of(&template);
                let read: Vec<usize> = (0..Self::ARGUMENTS)
                    .filter(|argument| reads.include(*argument))
                    .collect();
                assert_eq!(read, *expected, "{text}");
            }
        }
    }

    #[test]
    fn a_text_that_returns_only_literals_reads_nothing() {
        ReadsFixture::assert_reads(&[
            ("\"a\"", &[]),
            ("{{ let n = {0}; \"a\" }}", &[]),
            ("if {0}.len() > 0 {{ \"a\" }} else {{ \"b\" }}", &[]),
            (
                "if {0} {{ \"a\" }} else if {1} {{ \"b\" }} else {{ \"c\" }}",
                &[],
            ),
            ("match {0} {{ n if n > {1} => \"a\", _ => \"b\" }}", &[]),
        ]);
    }

    #[test]
    fn a_result_reads_each_argument_that_a_branch_returns() {
        ReadsFixture::assert_reads(&[
            ("{0}", &[0]),
            ("({0})", &[0]),
            ("{{ {{ {0} }} }}", &[0]),
            ("unsafe {{ {0} }}", &[0]),
            ("if {0} > 0 {{ {1} }} else {{ \"b\" }}", &[1]),
            (
                "if {0} > 0 {{ \"a\" }} else if {1} {{ \"b\" }} else {{ {2} }}",
                &[2],
            ),
            ("match {0} {{ 0 => {1}, _ => {{ {2} }} }}", &[1, 2]),
            ("{{ {0}; {1} }}", &[1]),
        ]);
    }

    #[test]
    fn a_result_reads_an_argument_through_an_operation() {
        ReadsFixture::assert_reads(&[
            ("{0}.trim()", &[0]),
            ("&{0}.name", &[0]),
            ("&{1}[{0}.len()..]", &[0, 1]),
            ("&{0}[1..]", &[0]),
            ("&{0}[..1]", &[0]),
            ("&{0}[..]", &[0]),
            ("&{0}[..=1]", &[0]),
            ("f({0}, 1..)", &[0]),
            ("{0}..", &[0]),
            ("{{ let t = {0}; t::LONG }}", &[]),
            ("{{ let mut t = {1}; t::LONG = {0}; t }}", &[1]),
            ("&{1}[1..{0}]", &[0, 1]),
            ("std::convert::identity({0})", &[0]),
            ("({0}, 1).0", &[0]),
            ("vec![{0}, {1}]", &[0, 1]),
        ]);
    }

    #[test]
    fn a_result_reads_an_argument_through_a_name() {
        ReadsFixture::assert_reads(&[
            ("{{ let text = {0}; text }}", &[0]),
            ("{{ let text = {0}; let part = text.trim(); part }}", &[0]),
            ("match {0} {{ text => text }}", &[0]),
            (
                "match {0} {{ text if {1} => text.trim(), _ => \"b\" }}",
                &[0],
            ),
            (
                "{{ let mut text = \"a\"; if {1} {{ text = {0} }} text }}",
                &[0],
            ),
            (
                "{{ let mut row = {1}; (*row).name[0] = {0}; row }}",
                &[0, 1],
            ),
        ]);
    }

    #[test]
    fn a_name_reads_only_what_its_own_value_reads() {
        ReadsFixture::assert_reads(&[
            (
                "{{ let n = {0}; if n > 0 {{ {1} }} else {{ \"b\" }} }}",
                &[1],
            ),
            (
                "{{ let text = if {0} {{ \"a\" }} else {{ \"b\" }}; text }}",
                &[],
            ),
            ("{{ let text = {0}; let text = \"a\"; text }}", &[]),
            ("{{ let text = \"a\"; {{ let text = {0}; }} text }}", &[]),
            ("{{ let text = {0}; match 1 {{ text => text }} }}", &[]),
            ("{{ let text = {0}; a::text }}", &[]),
            ("{{ a = {0}; f() = {0}; \"b\" }}", &[]),
            ("match {0} {{ None => None, _ => None }}", &[]),
            ("match {0} {{ true => true, _ => false }}", &[]),
        ]);
    }

    #[test]
    fn a_closure_reads_all_that_it_captures() {
        ReadsFixture::assert_reads(&[
            ("|| {{ if {0} {{ 1 }} else {{ 2 }} }}", &[0]),
            ("{{ let n = {0}; move || {{ let m = n; 1 }} }}", &[]),
            ("{{ let n = {0}; || {{ let m = n; 1 }} }}", &[0]),
            ("{{ let n = {0}; {1}.map(|n| n) }}", &[1]),
        ]);
    }

    #[test]
    fn a_text_that_the_tree_does_not_hold_reads_nothing() {
        ReadsFixture::assert_reads(&[("{{ loop {{ break {0} }} }}", &[])]);
    }
}
