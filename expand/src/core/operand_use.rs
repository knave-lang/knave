use super::expression_operators::{BinaryOperator, UnaryOperator};
use super::macro_operands::{MacroOperands, OperandForm};
use super::standard_macro::StandardMacro;
use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OperandUse {
    Unevaluated,
    Untouched,
    Borrowed,
    PossiblyTaken,
    Taken,
}

impl OperandUse {
    pub fn of_each(template: &ParsedTemplate) -> Vec<Self> {
        let operation = template.operation();
        let written = template.placeholders().max().map_or(0, |last| last + 1);
        (0..written)
            .map(|argument| match operation.expression() {
                _ if template.borrows(argument) => Self::Borrowed,
                Ok(expression) => OperandSearch { argument }.value(expression),
                Err(_) => Self::PossiblyTaken,
            })
            .collect()
    }

    pub fn may_be_unevaluated_in(template: &ParsedTemplate, argument: usize) -> bool {
        template.text().contains(OperandSearch::QUOTING_MACRO)
            || template.placeholders().all(|index| index != argument)
    }
}

struct OperandSearch {
    argument: usize,
}

impl OperandSearch {
    const BORROWING_MACROS: [&'static str; 16] = [
        "assert",
        "assert_eq",
        "assert_ne",
        "debug_assert",
        "debug_assert_eq",
        "debug_assert_ne",
        "eprint",
        "eprintln",
        "format",
        "format_args",
        "panic",
        "print",
        "println",
        "unreachable",
        "write",
        "writeln",
    ];
    const TAKING_MACRO: &'static str = "vec";
    const QUOTING_MACRO: &'static str = "stringify";

    fn value(&self, expression: &TemplateExpression) -> OperandUse {
        match expression {
            TemplateExpression::Placeholder(index) if *index == self.argument => OperandUse::Taken,
            TemplateExpression::Binary(operator, left, right) => self
                .operand(*operator, left)
                .max(self.operand(*operator, right)),
            TemplateExpression::Index(collection, index) => {
                (self.read(collection, OperandUse::Borrowed)).max(self.value(index))
            }
            TemplateExpression::Match(value, arms) => {
                (self.read(value, OperandUse::PossiblyTaken)).max(self.strongest(arms))
            }
            _ => self.written_place(expression),
        }
    }

    fn written_place(&self, expression: &TemplateExpression) -> OperandUse {
        match expression {
            TemplateExpression::Reference {
                mutable: true,
                value,
            } => self.changed(value),
            TemplateExpression::Reference { value, .. } => self.read(value, OperandUse::Borrowed),
            TemplateExpression::Unary(UnaryOperator::Dereference, value)
            | TemplateExpression::Field(value) => self.read(value, OperandUse::PossiblyTaken),
            TemplateExpression::Ignored(value) => self.read(value, OperandUse::Untouched),
            _ => self.called(expression),
        }
    }

    fn changed(&self, place: &TemplateExpression) -> OperandUse {
        match place.unwrapped() {
            TemplateExpression::Index(collection, index) => {
                self.changed(collection).max(self.value(index))
            }
            TemplateExpression::Field(owner)
            | TemplateExpression::Unary(UnaryOperator::Dereference, owner) => self.changed(owner),
            whole => self.read(whole, OperandUse::PossiblyTaken),
        }
    }

    fn called(&self, expression: &TemplateExpression) -> OperandUse {
        match expression {
            TemplateExpression::Call(head, passed)
            | TemplateExpression::MethodCall(head, passed) => {
                (self.read(head, OperandUse::PossiblyTaken)).max(self.strongest(passed))
            }
            TemplateExpression::Closure(body) => match self.value(body) {
                OperandUse::Borrowed => OperandUse::PossiblyTaken,
                used => used,
            },
            TemplateExpression::Macro(path, _, operands) => self.in_macro(path, operands),
            _ => (expression.children().into_iter())
                .map(|child| self.value(child))
                .max()
                .unwrap_or(OperandUse::Unevaluated),
        }
    }

    fn operand(&self, operator: BinaryOperator, operand: &TemplateExpression) -> OperandUse {
        if operator.compares() {
            self.read(operand, OperandUse::Borrowed)
        } else {
            self.value(operand)
        }
    }

    fn read(&self, place: &TemplateExpression, used: OperandUse) -> OperandUse {
        match place.unwrapped() {
            TemplateExpression::Placeholder(index) if *index == self.argument => used,
            TemplateExpression::Field(owner)
            | TemplateExpression::Unary(UnaryOperator::Dereference, owner) => {
                self.read(owner, used)
            }
            other => self.value(other),
        }
    }

    fn strongest(&self, values: &[TemplateExpression]) -> OperandUse {
        (values.iter().map(|value| self.value(value)).max()).unwrap_or(OperandUse::Unevaluated)
    }

    fn in_macro(&self, path: &[&str], operands: &MacroOperands) -> OperandUse {
        let Some(form) = operands.form_of(self.argument) else {
            return OperandUse::Unevaluated;
        };
        match StandardMacro::named_by(path) {
            Some(Self::QUOTING_MACRO) => OperandUse::Unevaluated,
            Some(name) if Self::evaluates_its_operands(name) => Self::evaluated(name, form),
            _ => OperandUse::PossiblyTaken,
        }
    }

    fn evaluated(name: &str, form: OperandForm) -> OperandUse {
        match form {
            OperandForm::Unclear => OperandUse::PossiblyTaken,
            OperandForm::Combined => OperandUse::Taken,
            OperandForm::Whole if name == Self::TAKING_MACRO => OperandUse::Taken,
            OperandForm::Whole | OperandForm::Referenced => OperandUse::Borrowed,
        }
    }

    fn evaluates_its_operands(name: &str) -> bool {
        name == Self::TAKING_MACRO || Self::BORROWING_MACROS.contains(&name)
    }
}

#[cfg(test)]
mod tests {
    use super::OperandUse;
    use crate::core::ParsedTemplate;

    struct UseFixture;

    impl UseFixture {
        fn assert_first_argument(used: OperandUse, templates: &[&str]) {
            for text in templates {
                let template = ParsedTemplate::parse(text).expect("a valid template");
                let first = OperandUse::of_each(&template).first().copied();
                assert_eq!(first.unwrap_or(OperandUse::Unevaluated), used, "{text}");
            }
        }

        fn assert_in_each_macro(used: OperandUse, written: &str) {
            let evaluated = [
                format!("println!(\"\", {written})"),
                format!("assert_eq!({written}, 1)"),
                format!("assert_eq!(1, {written})"),
                format!("vec![{written}]"),
            ];
            Self::assert_first_argument(used, &evaluated.each_ref().map(String::as_str));
            let unknown = format!("other::println!({written})");
            Self::assert_first_argument(OperandUse::PossiblyTaken, &[&unknown]);
        }
    }

    #[test]
    fn a_template_borrows_what_it_marks_compares_indexes_or_prints() {
        UseFixture::assert_first_argument(
            OperandUse::Borrowed,
            &[
                "{&0}.len()",
                "{&0} == {&1}",
                "{0} == {1}",
                "{1} < ({0})",
                "{0}.name != {1}",
                "(&{0}).len()",
                "&{0}.name",
                "{0}[{1}]",
                "println!(\"{{}}\", {0})",
                "std::format!(\"{{}} {{}}\", {1}, &{0})",
                "write!({0}, \"x\")",
                "println!(\"{{name}}\", name = {0})",
                "if {0} == {1} {{ 1 }} else {{ 2 }}",
                "{{ let ref z = {0}; z.len() }}",
                "{{ let ref z = {0}.name; z.len() }}",
                "match {0} {{ ref z => z.len() }}",
                "match {0} {{ 0 => 1, ref z => *z, _ => 2 }}",
            ],
        );
    }

    #[test]
    fn a_template_may_take_what_it_borrows_as_mutable() {
        UseFixture::assert_first_argument(
            OperandUse::PossiblyTaken,
            &[
                "[&mut {0}].len() as i64",
                "std::mem::take(&mut {0})",
                "&mut {0}.name",
                "&mut {0}[1]",
                "&mut {0}[1].name",
                "&mut *{0}[1]",
                "(&mut {0}).len()",
                "&&mut {0}",
                "{{ let ref mut z = {0}; z.len() }}",
            ],
        );
    }

    #[test]
    fn a_macro_borrows_the_operand_that_it_reads_through_a_reference_or_compares() {
        UseFixture::assert_first_argument(
            OperandUse::Borrowed,
            &[
                "vec![&{0}]",
                "vec![&{0}, &{1}]",
                "vec![{1}, &{0}]",
                "vec![&&{0}]",
                "vec![{1} == {0}]",
                "vec![{1} != {0}]",
                "vec![{1} <= {0}]",
                "vec![{1} >= {0}]",
                "vec![{1} == &{0}]",
                "vec![{1} + &{0}]",
                "vec![{1}, x += &{0}]",
                "std::vec![&{0}]",
                "alloc::vec![&{0}]",
                "println!(\"{{}}\", &{0})",
                "println!(\"{{name}}\", name = &{0})",
                "assert!({1} == {0})",
            ],
        );
    }

    #[test]
    fn an_operator_beside_a_macro_operand_takes_it_or_compares_it() {
        use OperandUse::{Borrowed, PossiblyTaken, Taken};
        for (operator, before, after) in [
            ("==", Borrowed, Borrowed),
            ("!=", Borrowed, Borrowed),
            ("<", Borrowed, Borrowed),
            ("<=", Borrowed, Borrowed),
            (">", Borrowed, Borrowed),
            (">=", Borrowed, Borrowed),
            ("+", Taken, Taken),
            ("-", Taken, Taken),
            ("*", Taken, Taken),
            ("/", Taken, Taken),
            ("%", Taken, Taken),
            ("^", Taken, Taken),
            ("&", Taken, Taken),
            ("|", PossiblyTaken, Taken),
            ("<<", Taken, PossiblyTaken),
            (">>", Taken, Taken),
            ("..", Taken, Taken),
            ("..=", Taken, Taken),
            ("&&", PossiblyTaken, PossiblyTaken),
            ("||", PossiblyTaken, Taken),
            ("=", Taken, PossiblyTaken),
            ("+=", Taken, Taken),
            ("-=", Taken, Taken),
            ("*=", Taken, Taken),
            ("/=", Taken, Taken),
            ("%=", Taken, Taken),
            ("^=", Taken, Taken),
            ("&=", Taken, Taken),
            ("|=", Taken, Taken),
            ("<<=", Taken, Taken),
            (">>=", Taken, Taken),
        ] {
            for (written, used) in [
                (format!("x.y {operator} {{0}}"), before),
                (format!("{{0}} {operator} x"), after),
            ] {
                UseFixture::assert_in_each_macro(used, &written);
            }
        }
    }

    #[test]
    fn a_range_without_a_start_or_an_end_takes_its_macro_operand() {
        for written in ["..{0}", "..={0}", "{0}.."] {
            UseFixture::assert_in_each_macro(OperandUse::Taken, written);
        }
    }

    #[test]
    fn the_tighter_operator_decides_for_a_macro_operand() {
        for (written, used) in [
            ("x == {0} + y", OperandUse::Taken),
            ("x + {0} == y", OperandUse::Taken),
            ("x == {0} || y", OperandUse::Borrowed),
            ("x += {0} == y", OperandUse::Borrowed),
            ("x..{0} + y", OperandUse::Taken),
            ("&{0} + y", OperandUse::Borrowed),
            ("&{0} == y", OperandUse::Borrowed),
            ("x..=&{0}", OperandUse::Borrowed),
            ("x * &{0}", OperandUse::Borrowed),
            ("*&{0}", OperandUse::Borrowed),
            ("x == *&{0}", OperandUse::Borrowed),
            ("&{0} += y", OperandUse::Taken),
            ("x & {0} == y", OperandUse::Taken),
            ("x & {0}.y", OperandUse::PossiblyTaken),
        ] {
            UseFixture::assert_in_each_macro(used, written);
        }
    }

    #[test]
    fn a_macro_may_take_an_operand_after_what_no_operator_explains() {
        for written in [
            "x == *{0}",
            "&mut {0}",
            "&&mut {0}",
            "&mut {0} == x",
            "x == -{0}",
            "!{0}",
            "return -{0}",
            "return &{0}",
            "|x| {0}",
            "|x| &{0}",
            "move || {0}",
            "x & &{0}",
            "x == {0} & &y",
            "{0} < <X as Y>::Z",
            "{0} as X",
            "&{0} = x",
        ] {
            UseFixture::assert_in_each_macro(OperandUse::PossiblyTaken, written);
        }
    }

    #[test]
    fn a_formatting_macro_borrows_only_a_value_that_it_names() {
        for (text, used) in [
            ("println!(\"\", x = {0})", OperandUse::Borrowed),
            ("println!(\"\", {1}, x = {0})", OperandUse::Borrowed),
            ("println!(\"\", x = {0} + {1})", OperandUse::Taken),
            ("println!(\"\", x.y = {0})", OperandUse::Taken),
            ("println!(\"\", *x = {0})", OperandUse::Taken),
            ("println!(\"\", x += {0})", OperandUse::Taken),
            ("assert_eq!((), x = {0})", OperandUse::PossiblyTaken),
            ("assert_eq!(x = {0}, ())", OperandUse::Taken),
        ] {
            UseFixture::assert_first_argument(used, &[text]);
        }
    }

    #[test]
    fn a_macro_of_another_crate_may_take_its_operand() {
        UseFixture::assert_first_argument(
            OperandUse::PossiblyTaken,
            &[
                "other::vec![{0}]",
                "other::vec![&{0}]",
                "other::println!({0})",
                "other::stringify!({0})",
                "crate::std::vec![{0}]",
            ],
        );
    }

    #[test]
    fn a_template_leaves_the_place_that_it_binds_to_no_name() {
        UseFixture::assert_first_argument(
            OperandUse::Untouched,
            &[
                "{{ let _ = {0}; 1 }}",
                "{{ let _ = {0}.name; 1 }}",
                "match {0} {{ _ => 1 }}",
                "match {0} {{ _ if {1} => 1, _ => 2 }}",
            ],
        );
    }

    #[test]
    fn a_template_evaluates_no_argument_that_it_quotes_or_never_names() {
        UseFixture::assert_first_argument(
            OperandUse::Unevaluated,
            &[
                "7",
                "f({1})",
                "stringify!({0})",
                "\"{0}\"",
                "vec![{1}]",
                "{1}.len()",
            ],
        );
    }

    #[test]
    fn a_template_takes_what_it_passes_binds_or_returns() {
        UseFixture::assert_first_argument(
            OperandUse::Taken,
            &[
                "{0}",
                "f({0})",
                "{1}.push({0})",
                "({0}, 1)",
                "[{0}]",
                "vec![{1}, {0}]",
                "vec![&{0}, {0}]",
                "vec![{1} & {0}]",
                "vec![{1}? & {0}]",
                "vec![f() & {0}]",
                "vec![x = {0}]",
                "vec![x += {0}]",
                "vec![x <<= {0}]",
                "vec![0..={0}]",
                "{0} + {1}",
                "!{0}",
                "{1}[{0}]",
                "&mut {1}[{0}]",
                "{1} = {0}",
                "{{ let x = {0}; x }}",
                "{{ {0} }}",
                "|x| f({0})",
                "({&0}.len(), {0})",
                "match {1} {{ 0 => {0}, _ => {2} }}",
                "{{ let _ = f({0}); 1 }}",
            ],
        );
    }

    #[test]
    fn a_method_a_field_a_pattern_or_an_unread_form_may_take_its_operand() {
        UseFixture::assert_first_argument(
            OperandUse::PossiblyTaken,
            &[
                "{0}.len()",
                "{0}.name.len()",
                "{0}.name",
                "*{0}",
                "{0}({1})",
                "match {0} {{ 0 => 1, _ => 2 }}",
                "match {0} {{ _ if {1} => 1, z => z }}",
                "match {0} {{ ref z if z.len() > 1 => 1, z => z.len() }}",
                "if let ref z = {0} {{ z.len() }} else {{ 1 }}",
                "|x| x == {0}",
                "dbg!({0})",
                "println!(\"{{}}\", f({0}))",
                "println!(\"{{}}\", {0}.len())",
                "vec![{0}; 2]",
                "vec![(&{0}, 1)]",
                "vec![&{0}.name]",
                "vec![*{0}]",
                "vec![!{0}]",
                "vec![-{0}]",
                "vec![{1} | {0}]",
                "vec![|| {0}]",
                "vec![|| &{0}]",
                "vec![{1} && {0}]",
                "vec![{1} & &{0}]",
                "vec![&raw const {0}]",
                "vec![1; {0}]",
                "{0}?",
            ],
        );
    }
}
