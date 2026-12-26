use super::evaluated_paths::EvaluatedPaths;
use super::template::ParsedTemplate;
use super::template_code::TemplateCode;

pub struct TemplateFlow {
    paths: EvaluatedPaths,
    skipped_before_a_later_argument: Vec<usize>,
}

impl TemplateFlow {
    pub fn of(template: &ParsedTemplate) -> Self {
        let places = TemplateCode::of(template).places();
        Self {
            paths: places.paths,
            skipped_before_a_later_argument: places.skipped_before_a_later_argument,
        }
    }

    pub fn always_evaluates(&self, argument: usize) -> bool {
        self.paths.always_evaluate(argument)
    }

    pub fn always_precedes_later_arguments(&self, argument: usize) -> bool {
        !(self.skipped_before_a_later_argument).contains(&argument)
    }

    pub fn always_leaves(&self) -> bool {
        self.paths == EvaluatedPaths::NoneArrive
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateFlow;
    use crate::core::ParsedTemplate;

    struct FlowFixture;

    impl FlowFixture {
        fn flow(text: &str) -> TemplateFlow {
            TemplateFlow::of(&ParsedTemplate::parse(text).expect("a template"))
        }

        fn assert_evaluated(cases: &[(&str, &[usize])]) {
            for (text, evaluated) in cases {
                let flow = Self::flow(text);
                let found: Vec<usize> = (0..4)
                    .filter(|argument| flow.always_evaluates(*argument))
                    .collect();
                assert_eq!(found, *evaluated, "{text}");
            }
        }

        fn assert_preceding(cases: &[(&str, &[usize])]) {
            for (text, preceding) in cases {
                let flow = Self::flow(text);
                let found: Vec<usize> = (0..3)
                    .filter(|argument| flow.always_precedes_later_arguments(*argument))
                    .collect();
                assert_eq!(found, *preceding, "{text}");
            }
        }

        fn assert_leaving(texts: &[&str]) {
            for text in texts {
                assert!(Self::flow(text).always_leaves(), "{text}");
            }
        }

        fn assert_continuing(texts: &[&str]) {
            for text in texts {
                assert!(!Self::flow(text).always_leaves(), "{text}");
            }
        }
    }

    #[test]
    fn a_block_a_bitwise_or_and_a_format_string_skip_nothing() {
        FlowFixture::assert_evaluated(&[
            ("{{ let first = {0}; first + {1} }}", &[0, 1]),
            ("({0} | {1})", &[0, 1]),
            ("({0} & {1})", &[0, 1]),
            ("println!(\"{{}} && || {{}}\", {0}, {1})", &[0, 1]),
            ("unsafe {{ {0} }}", &[0]),
            ("Holder {{ first: {0}, second: {1} }}", &[0, 1]),
        ]);
    }

    #[test]
    fn a_closure_or_an_async_block_may_skip_its_body() {
        FlowFixture::assert_evaluated(&[
            ("{0}.map(|item| item + {1})", &[0]),
            ("{0}.map(|item| {{ {1} }}).max({2})", &[0, 2]),
            ("(|| {0}, {1})", &[1]),
            ("async move {{ {0} }}", &[]),
            ("{{ fn inner() {{ {0} }} {1} }}", &[1]),
        ]);
    }

    #[test]
    fn a_function_type_skips_nothing_after_its_statement() {
        FlowFixture::assert_evaluated(&[(
            "{{ let call: fn(i64) -> i64 = pick; {{ call({0}) }} }}",
            &[0],
        )]);
    }

    #[test]
    fn a_choice_evaluates_its_head_and_may_skip_each_branch() {
        FlowFixture::assert_evaluated(&[
            ("if {0} {{ {1} }} else {{ {2} }}", &[0]),
            ("if {0} {{ 1 }} else if {1} {{ 2 }} else {{ {2} }}", &[0]),
            ("if {0} {{ {1} }} else {{ f({2}, {1}) }}", &[0, 1]),
            (
                "if {0} {{ {2} }} else if {1} {{ {2} }} else {{ {2} }}",
                &[0, 2],
            ),
            ("if {0} {{ {2} }} else if {1} {{ {2} }}", &[0]),
            ("{{ if {0} {{ return; }} else {{ {1}; }} }}", &[0, 1]),
            ("match {0} {{ 1 => {1}, _ => {{ {1} }} }}", &[0, 1]),
            ("match {0} {{ 1 => {{ {1} }} _ => {1} }}", &[0, 1]),
            ("match {0} {{ 1 => {{ {1} }} _ => 2, }}", &[0]),
            (
                "match {0} {{ Some(at) => f(at, {1}), None => return }}",
                &[0, 1],
            ),
            (
                "match {0} {{ 1 => if {1} {{ {2} }} else {{ 3 }} _ => {2} }}",
                &[0],
            ),
            ("{{ if {0} {{ 1; }} {1} }}", &[0, 1]),
            ("match {0} {{ 1 if {1} => {2}, _ => {3} }}", &[0]),
            ("match {{ {0} }} {{ 1 => {1}, _ => 2 }}", &[0]),
            ("if !({0}) {{ {1} }}", &[0]),
            (
                "{{ let Some(first) = {0} else {{ return {1} }}; {2} }}",
                &[0, 2],
            ),
        ]);
    }

    #[test]
    fn an_argument_may_be_skipped_before_a_later_one() {
        FlowFixture::assert_preceding(&[
            ("f({0}, {1}, {2})", &[0, 1, 2]),
            ("if {0} {{ f({1}, {2}) }}", &[0, 1, 2]),
            ("if {0} {{ {1} }} else {{ {2} }}", &[0, 2]),
            ("if {0} {{ {1} }} else {{ return {2} }}", &[0, 2]),
            (
                "if {0} {{ {1} }} else {{ std::process::exit({2}) }}",
                &[0, 2],
            ),
            (
                "if {0} {{ panic!(\"{{}}\", {1}) }} else {{ panic!(\"{{}}\", {2}) }}",
                &[0, 2],
            ),
            ("{{ if {0} {{ return; }} f({1}, {2}) }}", &[0, 1, 2]),
            ("({0} && {1}, {2})", &[0, 2]),
            ("{{ if {0} {{ return; f({2}) }} {1} }}", &[0, 1, 2]),
        ]);
    }

    #[test]
    fn a_statement_ends_what_its_expressions_open() {
        FlowFixture::assert_evaluated(&[
            ("{{ {0} && {1}; {2} }}", &[0, 2]),
            (
                "{{ let call: fn(i64) -> i64 = pick; Holder {{ first: {0} }} }}",
                &[0],
            ),
        ]);
    }

    #[test]
    fn a_value_with_braces_within_a_head_opens_no_body() {
        FlowFixture::assert_evaluated(&[("if f(Holder {{ first: {0} }}, {1}) {{ {2} }}", &[0, 1])]);
    }

    #[test]
    fn a_block_within_the_value_of_an_arm_does_not_end_the_arm() {
        FlowFixture::assert_evaluated(&[(
            "match {0} {{ first => f(first) + unsafe {{ {1} }} + {2} }}",
            &[0, 1, 2],
        )]);
    }

    #[test]
    fn a_match_of_one_arm_without_a_guard_evaluates_its_arm() {
        FlowFixture::assert_evaluated(&[
            ("match {0} {{ first => first + {1} }}", &[0, 1]),
            (
                "match {0} {{ first => {{ f(first, {1}) }} }} + {2}",
                &[0, 1, 2],
            ),
            ("match {0} {{ first if {1} && {2} => {3} }}", &[0, 1, 3]),
        ]);
    }

    #[test]
    fn a_loop_evaluates_what_runs_before_its_first_exit() {
        FlowFixture::assert_evaluated(&[
            ("{{ while {0} {{ {1}; }} {2} }}", &[0, 2]),
            ("{{ for item in {0} {{ {1}; }} {2} }}", &[0, 2]),
            ("loop {{ let first = {0}; break first; }}", &[0]),
            ("loop {{ break {0}; }}", &[0]),
            ("loop {{ if {0} {{ break 1; }} break {1}; }}", &[0]),
            ("loop {{ if {0} {{ continue; }} break {1}; }}", &[0, 1]),
            (
                "loop {{ if {0} {{ continue; }} else {{ {1}; }} break; }}",
                &[0, 1],
            ),
            ("{{ if {0} {{ break; }} {1} }}", &[0]),
            ("{{ loop {{ break; }} {0} }}", &[0]),
        ]);
    }

    #[test]
    fn a_labeled_exit_may_skip_the_rest_of_its_own_block() {
        FlowFixture::assert_evaluated(&[
            (
                "'done: {{ if {0} {{ break 'done 1; }} {1} }} + {2}",
                &[0, 2],
            ),
            (
                "'done: loop {{ loop {{ if {0} {{ break 'done; }} break; }} {1} }}",
                &[0],
            ),
            ("'done: loop {{ loop {{ break; }} break 'done {0}; }}", &[0]),
        ]);
    }

    #[test]
    fn the_right_side_of_a_logical_operator_may_be_skipped() {
        FlowFixture::assert_evaluated(&[
            ("({0} && {1}, {2})", &[0, 2]),
            ("({0} || {1})", &[0]),
            ("if {0} && {1} {{ {2} }} else {{ 1 }}", &[0]),
            ("{{ if {0} && {1} {{ 1; }} {2} }}", &[0, 2]),
            ("same(&&{0})", &[0]),
        ]);
    }

    #[test]
    fn a_text_that_leaves_early_reaches_no_later_read() {
        FlowFixture::assert_evaluated(&[
            ("{{ let first = {0}?; first + {1} }}", &[0, 1]),
            ("{{ if {0} {{ return; }} {1} }}", &[0, 1]),
        ]);
    }

    #[test]
    fn a_macro_evaluates_what_the_standard_library_says() {
        FlowFixture::assert_evaluated(&[
            ("assert!({0}, \"{{}}\", {1})", &[0]),
            ("assert_eq!({0}, {1}, \"{{}}\", {2})", &[0, 1]),
            ("debug_assert!({0})", &[]),
            ("debug_assert_eq!({0}, {1})", &[]),
            ("matches!({0}, 1)", &[0]),
            ("vec![{0}; {1}]", &[0, 1]),
            ("std::format!(\"{{}}\", {0})", &[0]),
            ("other::format!(\"{{}}\", {0})", &[]),
            ("crate::maybe!({0}) + {1}", &[1]),
        ]);
    }

    #[test]
    fn a_placeholder_is_evaluated_when_one_of_its_places_is() {
        FlowFixture::assert_evaluated(&[
            ("({0} && {1}, {1})", &[0, 1]),
            ("\"{0}\".len()", &[]),
            ("7", &[]),
        ]);
    }

    #[test]
    fn a_text_that_ends_in_a_panic_an_exit_or_a_return_leaves() {
        FlowFixture::assert_leaving(&[
            "panic!(\"{{}}\", {0})",
            "std::panic!()",
            "unreachable!()",
            "todo!()",
            "unimplemented!()",
            "std::process::exit({0})",
            "std::process::abort()",
            "std::panic::panic_any({0})",
            "return {0}",
            "return",
            "{{ println!(\"bye\"); panic!(\"{{}}\", {0}) }}",
            "match {0} {{ code => std::process::exit(code) }}",
            "if {0} {{ return; }} else {{ panic!() }}",
        ]);
    }

    #[test]
    fn a_loop_with_no_way_out_leaves() {
        FlowFixture::assert_leaving(&[
            "loop {{ }}",
            "loop {{ if {0} {{ return; }} }}",
            "loop {{ loop {{ break; }} }}",
        ]);
        FlowFixture::assert_continuing(&[
            "loop {{ if {0} {{ break; }} }}",
            "'done: {{ loop {{ break 'done; }} }}",
            "while {0} {{ }}",
        ]);
    }

    #[test]
    fn a_text_that_may_go_on_does_not_leave() {
        FlowFixture::assert_continuing(&[
            "{0} + 1",
            "if {0} {{ panic!() }}",
            "{0} || panic!()",
            "{0}.unwrap_or_else(|| panic!())",
            "{{ let stop = || {{ return; }}; stop() }}",
            "{{ fn stop() {{ panic!() }} {0} }}",
            "{0}?",
            "break",
            "continue",
            "assert!({0})",
            "crate::panic!()",
            "crate::process::exit({0})",
            "exit({0})",
        ]);
    }
}
