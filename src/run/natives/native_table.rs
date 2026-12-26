use super::arithmetic::Arithmetic;
use super::comparison::Comparison;
use super::format_text::FormatText;
use super::formatting::Formatting;
use super::native_call::{Native, NativeFunction};
use super::operands::Operands;
use crate::core::PrimitiveType;
use crate::types::Type;

pub struct NativeTable;

pub struct NativeSignature {
    pub parameters: Vec<Type>,
    pub result: Type,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeRefusal {
    UnknownName,
    OtherTypes,
    OtherTemplate,
}

struct NativeRow {
    name: &'static str,
    function: NativeFunction,
    form: NativeForm,
}

#[derive(Clone, Copy)]
enum NativeForm {
    Arithmetic,
    Comparison,
    Format {
        rust_macro: &'static str,
        result: PrimitiveType,
    },
    StringLiteral,
}

impl NativeTable {
    const ROWS: [NativeRow; 9] = [
        NativeRow {
            name: "add",
            function: Arithmetic::add,
            form: NativeForm::Arithmetic,
        },
        NativeRow {
            name: "sub",
            function: Arithmetic::sub,
            form: NativeForm::Arithmetic,
        },
        NativeRow {
            name: "lt",
            function: Comparison::lt,
            form: NativeForm::Comparison,
        },
        NativeRow {
            name: "format",
            function: Formatting::format,
            form: NativeForm::Format {
                rust_macro: "format",
                result: PrimitiveType::String,
            },
        },
        NativeRow {
            name: "string-literal",
            function: Formatting::format,
            form: NativeForm::StringLiteral,
        },
        NativeRow {
            name: "print",
            function: Formatting::print,
            form: NativeForm::printing("print"),
        },
        NativeRow {
            name: "print-line",
            function: Formatting::print_line,
            form: NativeForm::printing("println"),
        },
        NativeRow {
            name: "print-error",
            function: Formatting::print_error,
            form: NativeForm::printing("eprint"),
        },
        NativeRow {
            name: "print-error-line",
            function: Formatting::print_error_line,
            form: NativeForm::printing("eprintln"),
        },
    ];

    pub fn native(
        name: &str,
        template: &str,
        signature: &NativeSignature,
    ) -> Result<Native, NativeRefusal> {
        let row = (Self::ROWS.iter())
            .find(|row| row.name == name)
            .ok_or(NativeRefusal::UnknownName)?;
        let text = row
            .form
            .text(template)
            .ok_or(NativeRefusal::OtherTemplate)?;
        if row.form.takes(signature, &text) {
            Ok(Native::new(row.function, text))
        } else {
            Err(NativeRefusal::OtherTypes)
        }
    }
}

impl NativeForm {
    const fn printing(rust_macro: &'static str) -> Self {
        Self::Format {
            rust_macro,
            result: PrimitiveType::Unit,
        }
    }

    fn text(self, template: &str) -> Option<FormatText> {
        match self {
            Self::Arithmetic | Self::Comparison => Some(FormatText::default()),
            Self::Format { rust_macro, .. } => FormatText::of_macro(template, rust_macro),
            Self::StringLiteral => FormatText::of_string_literal(template),
        }
    }

    fn takes(self, signature: &NativeSignature, text: &FormatText) -> bool {
        Operands::of(&signature.parameters)
            .and_then(|operands| self.result(&operands, text))
            .is_some_and(|result| signature.result == Type::Primitive(result))
    }

    fn result(self, operands: &Operands, text: &FormatText) -> Option<PrimitiveType> {
        let printed = || text.prints(operands.primitives());
        match self {
            Self::Arithmetic => operands.shared_number(),
            Self::Comparison => operands.shared_number().map(|_| PrimitiveType::Bool),
            Self::Format { result, .. } => printed().then_some(result),
            Self::StringLiteral => printed().then_some(PrimitiveType::String),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NativeRefusal, NativeSignature, NativeTable};
    use crate::core::PrimitiveType;
    use crate::types::Type;

    struct TableFixture;

    impl TableFixture {
        const ADDITION: &str = "{0} + {1}";
        const LINE: &str = "println!(\"{format 0}\", {&0})";

        fn refusal(
            name: &str,
            template: &str,
            (parameters, result): (&[PrimitiveType], PrimitiveType),
        ) -> Option<NativeRefusal> {
            let signature = NativeSignature {
                parameters: (parameters.iter()).map(|p| Type::Primitive(*p)).collect(),
                result: Type::Primitive(result),
            };
            NativeTable::native(name, template, &signature).err()
        }
    }

    #[test]
    fn a_name_outside_the_table_is_unknown() {
        let signature: (&[PrimitiveType], _) = (&[], PrimitiveType::Unit);
        assert_eq!(
            TableFixture::refusal("bogus", TableFixture::ADDITION, signature),
            Some(NativeRefusal::UnknownName)
        );
    }

    #[test]
    fn a_native_takes_only_the_types_it_computes_with() {
        const NUMBER: PrimitiveType = PrimitiveType::I64;
        let cases: [(&str, &str, (&[PrimitiveType], _), _); 8] = [
            (
                "add",
                TableFixture::ADDITION,
                (&[NUMBER, NUMBER], NUMBER),
                true,
            ),
            ("add", TableFixture::ADDITION, (&[NUMBER], NUMBER), false),
            (
                "add",
                TableFixture::ADDITION,
                (&[NUMBER, NUMBER], PrimitiveType::I32),
                false,
            ),
            ("lt", "", (&[NUMBER, NUMBER], PrimitiveType::Bool), true),
            ("lt", "", (&[NUMBER, NUMBER], NUMBER), false),
            (
                "print-line",
                TableFixture::LINE,
                (&[NUMBER], PrimitiveType::Unit),
                true,
            ),
            (
                "print-line",
                TableFixture::LINE,
                (&[], PrimitiveType::Unit),
                false,
            ),
            (
                "print-line",
                TableFixture::LINE,
                (&[PrimitiveType::Unit], PrimitiveType::Unit),
                false,
            ),
        ];
        for (name, template, signature, taken) in cases {
            let expected = (!taken).then_some(NativeRefusal::OtherTypes);
            assert_eq!(TableFixture::refusal(name, template, signature), expected);
        }
    }

    #[test]
    fn a_format_native_reads_only_the_template_of_its_macro() {
        let signature: (&[PrimitiveType], _) = (&[], PrimitiveType::String);
        assert_eq!(
            TableFixture::refusal("format", "println!(\"a\")", signature),
            Some(NativeRefusal::OtherTemplate)
        );
        assert_eq!(
            TableFixture::refusal("string-literal", "\"a\".to_string()", signature),
            None
        );
    }
}
