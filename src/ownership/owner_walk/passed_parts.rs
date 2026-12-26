use super::declared_paths::DeclaredPaths;
use super::value_part::ValuePart;
use crate::types::Type;

pub(super) struct PassedParts<'s> {
    parameters: &'s [Type],
    sought: Vec<(Type, ValuePart)>,
}

impl<'s> PassedParts<'s> {
    pub(super) fn through(
        signature: &'s Type,
        types: &DeclaredPaths<'_>,
        read: &ValuePart,
    ) -> Option<Self> {
        let Type::Function(_, parameters, result) = signature else {
            return None;
        };
        let (declared, inner) = types.behind(result, read)?;
        let sought = Self::open_types(&declared).into_iter();
        Some(Self {
            parameters,
            sought: sought.map(|part| (part.clone(), inner.clone())).collect(),
        })
    }

    fn open_types(declared: &Type) -> Vec<&Type> {
        match declared.referent().innermost_referent() {
            open @ Type::Generic(_) => vec![open],
            Type::Named(_, arguments) => arguments.iter().flat_map(Self::open_types).collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn of_each_argument(&self) -> Vec<(usize, ValuePart)> {
        (self.parameters.iter().enumerate())
            .flat_map(|(position, parameter)| {
                (self.of_parameter(parameter).into_iter()).map(move |part| (position, part))
            })
            .collect()
    }

    fn of_parameter(&self, parameter: &Type) -> Vec<ValuePart> {
        (self.sought.iter())
            .flat_map(|(sought, inner)| {
                (ValuePart::each_declared_as(sought, parameter).into_iter())
                    .map(|path| path.of_part(inner))
            })
            .collect()
    }
}
