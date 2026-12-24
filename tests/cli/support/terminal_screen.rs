use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use crate::support::keys::Keys;

pub struct TerminalScreen {
    updates: Receiver<Vec<u8>>,
    shown: Vec<u8>,
    seen: usize,
}

impl TerminalScreen {
    pub const PROMPT_READY: &str = "\u{1b}[?2004h";
    const PATIENCE: Duration = Duration::from_secs(60);
    const CHUNK: usize = 4096;

    pub fn new(updates: Receiver<Vec<u8>>) -> Self {
        Self {
            updates,
            shown: Vec::new(),
            seen: 0,
        }
    }

    pub fn forward(stream: &mut impl std::io::Read, sender: &Sender<Vec<u8>>) -> Vec<u8> {
        let mut everything = Vec::new();
        let mut chunk = [0; Self::CHUNK];
        while let Ok(read @ 1..) = stream.read(&mut chunk) {
            everything.extend_from_slice(&chunk[..read]);
            sender.send(chunk[..read].to_vec()).ok();
        }
        everything
    }

    pub fn type_keys(
        &mut self,
        keys: &Keys,
        keyboard: &mut impl std::io::Write,
    ) -> Result<(), String> {
        let keys = match keys {
            Keys::AtPrompt(keys) => keys.as_bytes(),
            Keys::AtPromptAfter(output, keys) => {
                self.wait_for(output)?;
                keys.as_bytes()
            }
            Keys::AfterOutput(output, keys) => {
                self.wait_for(output)?;
                Self::press(keys.as_bytes(), keyboard);
                return Ok(());
            }
            Keys::BytesAtPrompt(bytes) => bytes,
        };
        self.wait_for(Self::PROMPT_READY)?;
        Self::press(keys, keyboard);
        Ok(())
    }

    fn press(keys: &[u8], keyboard: &mut impl std::io::Write) {
        keyboard
            .write_all(keys)
            .and_then(|()| keyboard.flush())
            .expect("the terminal recorder reads its input");
    }

    fn wait_for(&mut self, awaited: &str) -> Result<(), String> {
        while self.end_of_next(awaited).is_none() {
            let update = self.updates.recv_timeout(Self::PATIENCE).map_err(|_| {
                format!(
                    "the terminal never showed {awaited:?}: {:?}",
                    String::from_utf8_lossy(&self.shown)
                )
            })?;
            self.shown.extend(update);
        }
        self.seen = self
            .end_of_next(awaited)
            .expect("the awaited text was shown");
        Ok(())
    }

    fn end_of_next(&self, awaited: &str) -> Option<usize> {
        let awaited = awaited.as_bytes();
        self.shown[self.seen..]
            .windows(awaited.len())
            .position(|window| window == awaited)
            .map(|start| self.seen + start + awaited.len())
    }
}
