use crate::types::forms::{SyntheticCallSteps, TypeDisplays, UnknownResolution};

pub(in crate::types) trait StringPushTyping:
    UnknownResolution + SyntheticCallSteps + TypeDisplays
{
}

impl<C> StringPushTyping for C where C: UnknownResolution + SyntheticCallSteps + TypeDisplays {}
