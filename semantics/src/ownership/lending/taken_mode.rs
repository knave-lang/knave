use crate::ownership::functions::ParamMode;

#[derive(Clone, Copy)]
pub enum TakenMode {
    AsLent(ParamMode),
    TypedByValue(ParamMode),
}

impl TakenMode {
    pub fn only_reads(self) -> bool {
        let (Self::AsLent(mode) | Self::TypedByValue(mode)) = self;
        matches!(mode, ParamMode::Copy | ParamMode::Ref)
    }

    pub fn takes_a_mutable_borrow(self) -> bool {
        matches!(self, Self::AsLent(ParamMode::Ref | ParamMode::Mut))
    }
}
