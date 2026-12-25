use super::part_placement::PartPlacement;
use super::value_part::ValuePart;
use crate::types::Type;

pub struct TypeParts<'t> {
    ty: &'t Type,
    part: ValuePart,
}

impl<'t> TypeParts<'t> {
    pub fn of(ty: &'t Type) -> Self {
        Self {
            ty,
            part: ValuePart::WHOLE,
        }
    }

    pub fn exist_in(ty: &Type) -> bool {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::exist_in(inner),
            Type::Named(_, arguments) => {
                Self::are_told_apart(arguments) || arguments.iter().any(Self::exist_in)
            }
            _ => false,
        }
    }

    pub fn ty(&self) -> &'t Type {
        self.ty
    }

    pub fn part(&self) -> ValuePart {
        self.part
    }

    pub fn is_a_variable(&self) -> bool {
        matches!(self.ty, Type::Generic(_))
    }

    pub fn inner(&self) -> Vec<Self> {
        match self.ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => vec![Self {
                ty: inner,
                part: self.part,
            }],
            Type::Named(_, arguments) => self.arguments(arguments),
            _ => Vec::new(),
        }
    }

    pub fn placements_of(&self, moved: &Self) -> Vec<PartPlacement> {
        if self.ty == moved.ty {
            return vec![PartPlacement::moving(moved.part, self.part)];
        }
        if matches!(self.ty, Type::Function(..)) && self.ty.contains(moved.ty) {
            return vec![PartPlacement::spread(moved.part, self.part)];
        }
        (self.inner().iter())
            .flat_map(|inner| inner.placements_of(moved))
            .collect()
    }

    fn arguments(&self, arguments: &'t [Type]) -> Vec<Self> {
        let apart = Self::are_told_apart(arguments);
        (arguments.iter().enumerate())
            .map(|(position, ty)| Self {
                ty,
                part: if apart {
                    self.part.at(position)
                } else {
                    self.part
                },
            })
            .collect()
    }

    fn are_told_apart(arguments: &[Type]) -> bool {
        (2..=ValuePart::MOST_POSITIONS).contains(&arguments.len())
    }
}
