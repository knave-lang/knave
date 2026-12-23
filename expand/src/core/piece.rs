use super::access::Access;
use super::conversion::Conversion;
use super::print_format::PrintFormat;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Piece {
    Literal(String),
    Placeholder {
        index: usize,
        access: Access,
        conversion: Option<Conversion>,
    },
    TypePlaceholder {
        name: String,
    },
    TypeNamePlaceholder {
        name: String,
    },
    BinderPlaceholder {
        name: String,
    },
    FormatPlaceholder {
        index: usize,
    },
}

impl Piece {
    pub(super) const TYPE_NAME_WORD: &'static str = "name ";

    pub fn conversions_in(pieces: &[Self]) -> impl Iterator<Item = (usize, Conversion)> + '_ {
        pieces.iter().filter_map(Self::conversion)
    }

    pub fn conversion(&self) -> Option<(usize, Conversion)> {
        match self {
            Self::Placeholder {
                index,
                conversion: Some(conversion),
                ..
            } => Some((*index, *conversion)),
            _ => None,
        }
    }

    pub fn unconverted(&self) -> Self {
        match self {
            Self::Placeholder { index, access, .. } => Self::Placeholder {
                index: *index,
                access: *access,
                conversion: None,
            },
            other => other.clone(),
        }
    }

    pub fn type_parameter(&self) -> Option<&str> {
        match self {
            Self::TypePlaceholder { name } | Self::TypeNamePlaceholder { name } => Some(name),
            Self::Literal(_)
            | Self::Placeholder { .. }
            | Self::BinderPlaceholder { .. }
            | Self::FormatPlaceholder { .. } => None,
        }
    }

    pub fn written(&self) -> String {
        match self {
            Self::Literal(literal) => literal.replace('{', "{{").replace('}', "}}"),
            Self::Placeholder {
                index,
                conversion: Some(conversion),
                ..
            } => conversion.placeholder(*index),
            Self::Placeholder {
                index,
                access,
                conversion: None,
            } => format!("{{{}{index}}}", access.marker()),
            Self::TypePlaceholder { name } => format!("{{{name}}}"),
            Self::TypeNamePlaceholder { name } => format!("{{{}{name}}}", Self::TYPE_NAME_WORD),
            Self::BinderPlaceholder { name } => format!("{{!{name}}}"),
            Self::FormatPlaceholder { index } => PrintFormat::written(*index),
        }
    }

    pub(super) fn access_for(&self, argument: usize) -> Option<Access> {
        match self {
            Self::Placeholder { access, .. } if self.is_placeholder_of(argument) => Some(*access),
            _ => None,
        }
    }

    pub fn is_placeholder_of(&self, argument: usize) -> bool {
        matches!(self, Self::Placeholder { index, .. } if *index == argument)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::ParsedTemplate;

    #[test]
    fn each_piece_is_written_as_the_template_writes_it() {
        let text = "{{{0}}} {&1} {owned 2} {index 3} {target} {name target} {!left} {format 4}";
        let parsed = ParsedTemplate::parse(text).expect("a valid template");
        let written: String = parsed.pieces().iter().map(super::Piece::written).collect();
        assert_eq!(written, text);
    }
}
