use super::ModuleId;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct WritingModule([u8; Self::BYTES]);

impl WritingModule {
    const BYTES: usize = 3;

    pub fn id(self) -> Option<ModuleId> {
        let [low, middle, high] = self.0;
        let position = u32::from_le_bytes([low, middle, high, 0]);
        let index = position.checked_sub(1)?;
        Some(ModuleId::new(index as usize))
    }

    fn written_by(module: ModuleId) -> Self {
        let position = module.index() + 1;
        let [low, middle, high, excess @ ..] = position.to_le_bytes();
        assert!(
            excess.iter().all(|byte| *byte == 0),
            "fewer than 2^24 modules"
        );
        Self([low, middle, high])
    }
}

impl From<Option<ModuleId>> for WritingModule {
    fn from(module: Option<ModuleId>) -> Self {
        module.map_or_else(Self::default, Self::written_by)
    }
}

#[cfg(test)]
mod tests {
    use super::WritingModule;
    use crate::core::ModuleId;

    #[test]
    fn a_label_that_no_module_wrote_has_no_id() {
        assert_eq!(WritingModule::from(None).id(), None);
    }

    #[test]
    fn each_module_keeps_its_id() {
        for index in [0, 1, 0xff, 0x100, 0x1_0000, 0xff_fffe] {
            let module = ModuleId::new(index);
            assert_eq!(WritingModule::from(Some(module)).id(), Some(module));
        }
    }

    #[test]
    #[should_panic(expected = "fewer than 2^24 modules")]
    fn a_module_past_the_last_position_is_refused() {
        let _ = WritingModule::from(Some(ModuleId::new(0xff_ffff)));
    }
}
