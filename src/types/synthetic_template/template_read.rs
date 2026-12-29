#[derive(Clone, Copy)]
pub enum TemplateRead {
    EachItem,
    EachItemCopied,
    EachKey,
    LastArgument,
    ItemOfAnOption,
    WholeMap,
    Nothing,
}

impl TemplateRead {
    pub fn lends_only_its_collection(self) -> bool {
        match self {
            Self::EachItem | Self::EachItemCopied | Self::EachKey | Self::LastArgument => true,
            Self::ItemOfAnOption | Self::WholeMap | Self::Nothing => false,
        }
    }
}
