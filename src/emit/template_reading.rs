use super::component_method::ComponentMethod;
use super::fixed_result_call::FixedResultCall;
use super::indexed_place::IndexedPlace;
use super::vector_items::VectorItems;
use crate::core::{ParsedTemplate, TemplateExpression};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TemplateReading {
    Components,
    ReceiverAndComponents,
    IndexedComponents,
    Operands,
    ResolvedOperand,
    ResolvedReceiver(usize),
    Unknown,
}

impl TemplateReading {
    const BOX_CONSTRUCTOR: [&'static str; 2] = ["Box", "new"];
    const FORMAT_MACROS: [&'static str; 6] =
        ["eprint", "eprintln", "format", "panic", "print", "println"];

    pub(super) fn of(template: &str) -> Self {
        let Ok(parsed) = ParsedTemplate::parse(template) else {
            return Self::Unknown;
        };
        let operation = parsed.operation();
        let Ok(expression) = operation.expression() else {
            return Self::Unknown;
        };
        match expression.unwrapped() {
            place if IndexedPlace::of(place).is_some() => Self::IndexedComponents,
            TemplateExpression::MethodCall(receiver, arguments) => {
                Self::of_method(template, receiver, arguments)
            }
            TemplateExpression::Unary(_, operand) => {
                Self::ResolvedOperand.of_placeholders([operand])
            }
            TemplateExpression::Binary(_, left, right) => {
                Self::Operands.of_placeholders([left, right])
            }
            TemplateExpression::Macro(path) => Self::of_macro(template, path),
            other if Self::is_built_from_placeholders(other) => Self::Components,
            _ => Self::Unknown,
        }
    }

    fn of_method(
        template: &str,
        receiver: &TemplateExpression,
        arguments: &[TemplateExpression],
    ) -> Self {
        if ComponentMethod::of_template(template).is_some() && Self::are_placeholders(arguments) {
            return Self::ReceiverAndComponents;
        }
        match receiver.placeholder() {
            Some(position) if !FixedResultCall::is_whole(template) => {
                Self::ResolvedReceiver(position)
            }
            _ => Self::Unknown,
        }
    }

    fn of_placeholders<const COUNT: usize>(
        self,
        operands: [&TemplateExpression<'_>; COUNT],
    ) -> Self {
        let are_placeholders = (operands.iter()).all(|operand| operand.placeholder().is_some());
        if are_placeholders {
            self
        } else {
            Self::Unknown
        }
    }

    fn of_macro(template: &str, path: &[&str]) -> Self {
        if Self::is_format_macro(path) {
            Self::Operands
        } else if VectorItems::of_template(template).is_some() {
            Self::Components
        } else {
            Self::Unknown
        }
    }

    fn is_format_macro(path: &[&str]) -> bool {
        matches!(path, [name] if Self::FORMAT_MACROS.contains(name))
    }

    fn is_built_from_placeholders(expression: &TemplateExpression) -> bool {
        match expression.unwrapped() {
            TemplateExpression::Placeholder(_) => true,
            TemplateExpression::Tuple(items) | TemplateExpression::Array(items) => {
                Self::are_placeholders(items)
            }
            TemplateExpression::Reference { value, .. } => Self::is_built_from_placeholders(value),
            TemplateExpression::Call(callee, arguments) => {
                Self::boxes_a_placeholder(callee, arguments)
            }
            TemplateExpression::Assignment(None, _, value) => value.placeholder().is_some(),
            _ => false,
        }
    }

    fn boxes_a_placeholder(callee: &TemplateExpression, arguments: &[TemplateExpression]) -> bool {
        *callee.unwrapped() == TemplateExpression::Path(Self::BOX_CONSTRUCTOR.to_vec())
            && Self::are_placeholders(arguments)
    }

    fn are_placeholders(expressions: &[TemplateExpression]) -> bool {
        (expressions.iter()).all(|expression| expression.placeholder().is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateReading;

    #[test]
    fn a_built_value_reads_its_components() {
        for template in [
            "{0}",
            "({0}, {1})",
            "vec![{0}, {1}]",
            "vec![{0}; 2]",
            "&{0}",
            "&[{0}]",
            "Box::new({0})",
            "*{0} = {1}",
        ] {
            assert_eq!(
                TemplateReading::of(template),
                TemplateReading::Components,
                "{template}"
            );
        }
    }

    #[test]
    fn a_method_that_stores_an_argument_reads_its_receiver_first() {
        for template in ["{0}.push({1})", "{0}.unwrap_or({1})"] {
            assert_eq!(
                TemplateReading::of(template),
                TemplateReading::ReceiverAndComponents,
                "{template}"
            );
        }
    }

    #[test]
    fn an_index_reads_an_indexed_collection() {
        for template in [
            "&{0}[{index 1}]",
            "{0}[{index 1}] = {2}",
            "{0}[{index 1}][{index 2}] = {3}",
        ] {
            assert_eq!(
                TemplateReading::of(template),
                TemplateReading::IndexedComponents,
                "{template}"
            );
        }
    }

    #[test]
    fn an_operator_or_a_format_macro_reads_operands() {
        for template in ["{0} + {1}", "{&0} == {&1}", "println!(\"{{}}\", {0})"] {
            assert_eq!(
                TemplateReading::of(template),
                TemplateReading::Operands,
                "{template}"
            );
        }
    }

    #[test]
    fn a_template_that_does_not_parse_reads_in_an_unknown_way() {
        for template in ["{0", "{0} +"] {
            assert_eq!(
                TemplateReading::of(template),
                TemplateReading::Unknown,
                "{template}"
            );
        }
    }

    #[test]
    fn a_unary_operator_reads_a_resolved_operand() {
        for template in ["-{0}", "!{0}", "(-{0})"] {
            assert_eq!(
                TemplateReading::of(template),
                TemplateReading::ResolvedOperand,
                "{template}"
            );
        }
    }

    #[test]
    fn a_method_reads_a_receiver_of_a_named_type() {
        for (template, position) in [
            ("{0}.sqrt()", 0),
            ("{0}.max({1})", 0),
            ("{0}.push({1}.len())", 0),
            ("{1}.powf({0})", 1),
        ] {
            assert_eq!(
                TemplateReading::of(template),
                TemplateReading::ResolvedReceiver(position),
                "{template}"
            );
        }
    }

    #[test]
    fn every_other_template_reads_its_arguments_in_an_unknown_way() {
        for template in [
            "{0}.to_string()",
            "{0}.abs().sqrt()",
            "&{0}.abs()[{index 1}]",
            "({0}.len(), {1})",
            "[{0}.len()]",
            "Box::new({0}.len())",
            "Some::new({0})",
            "*{0} += {1}",
            "-{0}.abs()",
            "-{0} + {1}",
            "{0} + {1}.abs()",
            "*{0} = {1}.len()",
            "{0}[{index 1}] = {2}.len()",
            "assert!({0})",
            "std::println!({0})",
        ] {
            assert_eq!(
                TemplateReading::of(template),
                TemplateReading::Unknown,
                "{template}"
            );
        }
    }
}
