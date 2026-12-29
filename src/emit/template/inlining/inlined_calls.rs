use super::inlined_call::InlinedCall;
use crate::emit::template::Template;

pub(in crate::emit) struct InlinedCalls<'t> {
    written: &'t Template,
    rewritten: Option<Template>,
    calls: Vec<InlinedCall>,
}

impl<'t> InlinedCalls<'t> {
    pub(in crate::emit) fn of(
        written: &'t Template,
        arguments: usize,
        mut inlines: impl FnMut(usize, &[&str]) -> bool,
    ) -> Self {
        let mut inlined = Self {
            written,
            rewritten: None,
            calls: Vec::new(),
        };
        for position in 0..arguments {
            inlined.inline_call_of(position, &mut inlines);
        }
        inlined
    }

    fn inline_call_of(
        &mut self,
        position: usize,
        inlines: &mut impl FnMut(usize, &[&str]) -> bool,
    ) {
        let template = self.template();
        let Some(arguments) = template.parsed.called_arguments(position) else {
            return;
        };
        if !inlines(position, &arguments) {
            return;
        }
        let Some(without) = Self::without_call(template.parsed.text(), position) else {
            return;
        };
        let call = InlinedCall::new(position, &arguments);
        self.calls.push(call);
        self.rewritten = Some(Template::new(&without));
    }

    fn without_call(text: &str, argument: usize) -> Option<String> {
        let after_placeholder = Self::end_of_placeholder(text, argument)?;
        let call = &text[after_placeholder..];
        let open = call.len() - call.trim_start().len();
        if !call[open..].starts_with('(') {
            return None;
        }
        let after_call = open + call[open..].find(')')? + 1;
        Some(format!(
            "{}{}{}",
            &text[..after_placeholder],
            &call[..open],
            &call[after_call..]
        ))
    }

    fn end_of_placeholder(text: &str, argument: usize) -> Option<usize> {
        [format!("{{{argument}}}"), format!("{{&{argument}}}")]
            .iter()
            .find_map(|token| text.find(token).map(|start| start + token.len()))
    }

    pub(in crate::emit) fn template(&self) -> &Template {
        self.rewritten.as_ref().unwrap_or(self.written)
    }

    pub(in crate::emit) fn calls(&self) -> &[InlinedCall] {
        &self.calls
    }
}

#[cfg(test)]
mod tests {
    use super::InlinedCalls;
    use crate::emit::template::Template;

    struct InliningFixture;

    impl InliningFixture {
        const COMPARATOR: &str = "{0}.sort_by(|left, right| {1}(left, right).cmp(&0))";

        fn assert_inlined(template: &str, text: &str, calls: &[(usize, &[&str])]) {
            Self::assert_outcome(template, true, text, calls);
        }

        fn assert_kept(template: &str, inlines: bool) {
            Self::assert_outcome(template, inlines, template, &[]);
        }

        fn assert_outcome(template: &str, inlines: bool, text: &str, calls: &[(usize, &[&str])]) {
            let written = Template::new(template);
            let inlined = InlinedCalls::of(&written, 2, |_, _| inlines);
            assert_eq!(inlined.template().text(), text);
            let found: Vec<(usize, Vec<&str>)> = inlined
                .calls()
                .iter()
                .map(|call| (call.position(), call.arguments()))
                .collect();
            let expected: Vec<(usize, Vec<&str>)> = calls
                .iter()
                .map(|(position, arguments)| (*position, arguments.to_vec()))
                .collect();
            assert_eq!(found, expected);
        }
    }

    #[test]
    fn removes_each_call_that_is_inlined() {
        InliningFixture::assert_inlined(
            InliningFixture::COMPARATOR,
            "{0}.sort_by(|left, right| {1}.cmp(&0))",
            &[(1, &["left", "right"])],
        );
    }

    #[test]
    fn removes_every_call_of_a_template_with_several() {
        InliningFixture::assert_inlined(
            "f({0}(a), {1} (b))",
            "f({0}, {1} )",
            &[(0, &["a"]), (1, &["b"])],
        );
    }

    #[test]
    fn removes_a_borrowed_call() {
        InliningFixture::assert_inlined("f({&1}(a))", "f({&1})", &[(1, &["a"])]);
    }

    #[test]
    fn keeps_a_call_that_is_not_inlined() {
        InliningFixture::assert_kept(InliningFixture::COMPARATOR, false);
    }

    #[test]
    fn keeps_a_placeholder_without_a_call() {
        InliningFixture::assert_kept("{0}.len()", true);
    }

    #[test]
    fn keeps_a_call_without_a_closing_parenthesis() {
        InliningFixture::assert_kept("{0}(a", true);
    }

    #[test]
    fn keeps_a_call_of_an_owned_placeholder() {
        InliningFixture::assert_kept("{owned 0}(a)", true);
    }
}
