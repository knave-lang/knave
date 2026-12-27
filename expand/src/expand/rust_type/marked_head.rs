use crate::core::{ParameterMark, ParameterMarks};
use crate::diagnostic::Diagnostic;
use crate::expand::shape::Shape;
use crate::reader::{Form, FormKind};

pub(super) struct MarkedHead {
    unmarked: Form,
    marks: ParameterMarks,
}

impl MarkedHead {
    const ONE_YIELDED_HELP: &'static str =
        "mark one parameter `yielded`, because an iterator yields one type of item";

    pub(super) fn read(shape: &Shape<'_>, head: &Form) -> Result<Self, Diagnostic> {
        let mut marks = ParameterMarks::default();
        let Some([name, parameters @ ..]) = head.as_list() else {
            return Ok(Self {
                unmarked: head.clone(),
                marks,
            });
        };
        let mut parts = vec![name.clone()];
        for (position, parameter) in parameters.iter().enumerate() {
            let Some((variable, mark)) = Self::marked_parameter(parameter) else {
                parts.push(parameter.clone());
                continue;
            };
            if mark == ParameterMark::Yielded && marks.yielded_position().is_some() {
                return Err(shape.malformed_with_help(parameter, Self::ONE_YIELDED_HELP));
            }
            marks.add(position, mark);
            parts.push(variable.clone());
        }
        Ok(Self {
            unmarked: Form::new(FormKind::List(parts), head.span()),
            marks,
        })
    }

    pub(super) fn unmarked(&self) -> &Form {
        &self.unmarked
    }

    pub(super) fn into_marks(self) -> ParameterMarks {
        self.marks
    }

    fn marked_parameter(parameter: &Form) -> Option<(&Form, ParameterMark)> {
        let Some([variable, word]) = parameter.as_list() else {
            return None;
        };
        let mark = ParameterMark::named(word.as_symbol()?.name())?;
        Some((variable, mark))
    }
}
