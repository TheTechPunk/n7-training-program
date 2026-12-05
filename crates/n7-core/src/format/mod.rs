//! Save format layer. Each game edition is a [`Codec`]; the rest of the app only talks to
//! the trait, so the Original Trilogy (`.MassEffectSave`) codec can be added in v1.1
//! without touching the rules engine or the UI.

pub mod binary;
pub mod le;
pub mod le_data;

use serde::{Deserialize, Serialize};

use crate::Error;
pub use le_data::{Class, HeadMorph, PlotTable};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edition {
    /// Mass Effect Legendary Edition (2021), `.pcsav`.
    Legendary,
    /// Original Mass Effect (2007/2008 PC), `.MassEffectSave`. Planned for v1.1.
    Original,
}

/// Format-neutral view of a save: what the rules engine and the UI need.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveSummary {
    pub edition: Edition,
    pub is_export: bool,
    pub character_id: String,
    pub first_name: String,
    pub is_female: bool,
    pub class: Class,
    pub level: i32,
    pub origin: u8,
    pub notoriety: u8,
    pub credits: i32,
    pub face_code: String,
    pub has_head_morph: bool,
    pub base_level_name: String,
    pub plot: PlotTable,
}

pub trait Codec: Send + Sync {
    fn edition(&self) -> Edition;
    fn file_extension(&self) -> &'static str;
    fn sniff(&self, bytes: &[u8]) -> bool;
    fn summarize(&self, bytes: &[u8]) -> Result<SaveSummary, Error>;
    /// Reads only the custom face (if any) from one of the user's own saves.
    fn read_head_morph(&self, bytes: &[u8]) -> Result<(Option<HeadMorph>, String), Error>;
}

pub struct LeCodec;

impl Codec for LeCodec {
    fn edition(&self) -> Edition {
        Edition::Legendary
    }
    fn file_extension(&self) -> &'static str {
        "pcsav"
    }
    fn sniff(&self, bytes: &[u8]) -> bool {
        le::sniff(bytes)
    }
    fn summarize(&self, bytes: &[u8]) -> Result<SaveSummary, Error> {
        let s = le::read(bytes)?;
        Ok(SaveSummary {
            edition: Edition::Legendary,
            is_export: s.is_export(),
            character_id: s.character_id.clone(),
            first_name: s.player.first_name.clone(),
            is_female: s.player.is_female,
            class: s.player.player_class,
            level: s.player.level,
            origin: s.player.origin,
            notoriety: s.player.notoriety,
            credits: s.player.credits,
            face_code: s.player.face_code.clone(),
            has_head_morph: s.player.head_morph.is_some(),
            base_level_name: s.base_level_name.clone(),
            plot: s.plot,
        })
    }
    fn read_head_morph(&self, bytes: &[u8]) -> Result<(Option<HeadMorph>, String), Error> {
        let s = le::read(bytes)?;
        Ok((s.player.head_morph, s.player.face_code))
    }
}

/// Detects the edition of a save file from its bytes.
pub fn detect(bytes: &[u8]) -> Result<&'static dyn Codec, Error> {
    if LeCodec.sniff(bytes) {
        return Ok(&LeCodec);
    }
    if bytes.len() >= 4 && &bytes[..4] == b"RGMH" {
        return Err(Error::Unsupported(
            "This is an Original Trilogy save (.MassEffectSave). OT support is planned for v1.1."
                .into(),
        ));
    }
    Err(Error::Format("not a Mass Effect 1 save file".into()))
}
