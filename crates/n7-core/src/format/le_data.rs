//! Mass Effect 1 Legendary Edition save data (save version 50).
//!
//! Field order and types follow Trilogy Save Editor's `mass_effect_1_le` module
//! (CeCILL 2.1, by Karlitos; https://github.com/KarlitosVII/trilogy-save-editor), which
//! is GPL-compatible. This is an independent re-implementation without serde.
//!
//! Only the part of the save that a character export (`Char_NN.pcsav`) contains is
//! modelled. Regular career saves carry a squad and a "no export" world section after
//! `file_name`; those bytes are kept verbatim in [`SaveData::trailing`] so reading and
//! writing a career save is still byte-identical.

use serde::{Deserialize, Serialize};

use super::binary::{Reader, Result, Writer};
use crate::Error;

pub const SAVE_VERSION: i32 = 50;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Vector {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector {
    fn read(r: &mut Reader) -> Result<Self> {
        Ok(Self {
            x: r.f32()?,
            y: r.f32()?,
            z: r.f32()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.f32(self.x);
        w.f32(self.y);
        w.f32(self.z);
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Rotator {
    pub pitch: i32,
    pub yaw: i32,
    pub roll: i32,
}

impl Rotator {
    fn read(r: &mut Reader) -> Result<Self> {
        Ok(Self {
            pitch: r.i32()?,
            yaw: r.i32()?,
            roll: r.i32()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.i32(self.pitch);
        w.i32(self.yaw);
        w.i32(self.roll);
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct TimeStamp {
    pub seconds_since_midnight: i32,
    pub day: i32,
    pub month: i32,
    pub year: i32,
}

impl TimeStamp {
    fn read(r: &mut Reader) -> Result<Self> {
        Ok(Self {
            seconds_since_midnight: r.i32()?,
            day: r.i32()?,
            month: r.i32()?,
            year: r.i32()?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.i32(self.seconds_since_midnight);
        w.i32(self.day);
        w.i32(self.month);
        w.i32(self.year);
    }
}

/// The plot table: bools as a u32 bitfield (LSB first), ints and floats. Index = plot ID.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PlotTable {
    pub bool_words: Vec<u32>,
    pub ints: Vec<i32>,
    pub floats: Vec<f32>,
}

impl PlotTable {
    pub fn with_sizes(bool_words: usize, ints: usize, floats: usize) -> Self {
        Self {
            bool_words: vec![0; bool_words],
            ints: vec![0; ints],
            floats: vec![0.0; floats],
        }
    }

    pub fn get_bool(&self, id: usize) -> bool {
        self.bool_words
            .get(id / 32)
            .map(|w| w >> (id % 32) & 1 == 1)
            .unwrap_or(false)
    }

    pub fn set_bool(&mut self, id: usize, v: bool) {
        let word = id / 32;
        if word >= self.bool_words.len() {
            if !v {
                return;
            }
            self.bool_words.resize(word + 1, 0);
        }
        if v {
            self.bool_words[word] |= 1 << (id % 32);
        } else {
            self.bool_words[word] &= !(1 << (id % 32));
        }
    }

    pub fn get_int(&self, id: usize) -> i32 {
        self.ints.get(id).copied().unwrap_or(0)
    }

    pub fn set_int(&mut self, id: usize, v: i32) {
        if id >= self.ints.len() {
            self.ints.resize(id + 1, 0);
        }
        self.ints[id] = v;
    }

    pub fn set_bools(&self) -> Vec<usize> {
        (0..self.bool_words.len() * 32)
            .filter(|&i| self.get_bool(i))
            .collect()
    }

    fn read(r: &mut Reader) -> Result<Self> {
        Ok(Self {
            bool_words: r.vec(|r| r.u32())?,
            ints: r.vec(|r| r.i32())?,
            floats: r.vec(|r| r.f32())?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.vec(&self.bool_words, |w, v| w.u32(*v));
        w.vec(&self.ints, |w, v| w.i32(*v));
        w.vec(&self.floats, |w, v| w.f32(*v));
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PlotQuest {
    pub quest_counter: i32,
    pub quest_updated: bool,
    pub history: Vec<i32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Journal {
    pub quest_progress_counter: i32,
    pub quest_progress: Vec<PlotQuest>,
    pub quest_ids: Vec<i32>,
}

impl Journal {
    fn read(r: &mut Reader) -> Result<Self> {
        Ok(Self {
            quest_progress_counter: r.i32()?,
            quest_progress: r.vec(|r| {
                Ok(PlotQuest {
                    quest_counter: r.i32()?,
                    quest_updated: r.bool()?,
                    history: r.vec(|r| r.i32())?,
                })
            })?,
            quest_ids: r.vec(|r| r.i32())?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.i32(self.quest_progress_counter);
        w.vec(&self.quest_progress, |w, q| {
            w.i32(q.quest_counter);
            w.bool(q.quest_updated);
            w.vec(&q.history, |w, v| w.i32(*v));
        });
        w.vec(&self.quest_ids, |w, v| w.i32(*v));
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CodexPage {
    pub page: i32,
    pub is_new: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Codex {
    pub entries: Vec<Vec<CodexPage>>,
    pub ids: Vec<i32>,
}

impl Codex {
    fn read(r: &mut Reader) -> Result<Self> {
        Ok(Self {
            entries: r.vec(|r| {
                r.vec(|r| {
                    Ok(CodexPage {
                        page: r.i32()?,
                        is_new: r.bool()?,
                    })
                })
            })?,
            ids: r.vec(|r| r.i32())?,
        })
    }
    fn write(&self, w: &mut Writer) {
        w.vec(&self.entries, |w, e| {
            w.vec(e, |w, p| {
                w.i32(p.page);
                w.bool(p.is_new);
            })
        });
        w.vec(&self.ids, |w, v| w.i32(*v));
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct LinearColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

/// Shepard's face. Present only for a customised face; `None` means the default look.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct HeadMorph {
    pub hair_mesh: String,
    pub accessory_mesh: Vec<String>,
    pub morph_features: Vec<(String, f32)>,
    pub offset_bones: Vec<(String, Vector)>,
    pub lod0_vertices: Vec<Vector>,
    pub lod1_vertices: Vec<Vector>,
    pub lod2_vertices: Vec<Vector>,
    pub lod3_vertices: Vec<Vector>,
    pub scalar_parameters: Vec<(String, f32)>,
    pub vector_parameters: Vec<(String, LinearColor)>,
    pub texture_parameters: Vec<(String, String)>,
}

impl HeadMorph {
    pub fn read(r: &mut Reader) -> Result<Self> {
        let verts = |r: &mut Reader| r.vec(Vector::read);
        Ok(Self {
            hair_mesh: r.string()?,
            accessory_mesh: r.vec(|r| r.string())?,
            morph_features: r.vec(|r| Ok((r.string()?, r.f32()?)))?,
            offset_bones: r.vec(|r| Ok((r.string()?, Vector::read(r)?)))?,
            lod0_vertices: verts(r)?,
            lod1_vertices: verts(r)?,
            lod2_vertices: verts(r)?,
            lod3_vertices: verts(r)?,
            scalar_parameters: r.vec(|r| Ok((r.string()?, r.f32()?)))?,
            vector_parameters: r.vec(|r| {
                Ok((
                    r.string()?,
                    LinearColor {
                        r: r.f32()?,
                        g: r.f32()?,
                        b: r.f32()?,
                        a: r.f32()?,
                    },
                ))
            })?,
            texture_parameters: r.vec(|r| Ok((r.string()?, r.string()?)))?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.string(&self.hair_mesh);
        w.vec(&self.accessory_mesh, |w, s| w.string(s));
        w.vec(&self.morph_features, |w, (k, v)| {
            w.string(k);
            w.f32(*v);
        });
        w.vec(&self.offset_bones, |w, (k, v)| {
            w.string(k);
            v.write(w);
        });
        for lod in [
            &self.lod0_vertices,
            &self.lod1_vertices,
            &self.lod2_vertices,
            &self.lod3_vertices,
        ] {
            w.vec(lod, |w, v| v.write(w));
        }
        w.vec(&self.scalar_parameters, |w, (k, v)| {
            w.string(k);
            w.f32(*v);
        });
        w.vec(&self.vector_parameters, |w, (k, c)| {
            w.string(k);
            w.f32(c.r);
            w.f32(c.g);
            w.f32(c.b);
            w.f32(c.a);
        });
        w.vec(&self.texture_parameters, |w, (k, v)| {
            w.string(k);
            w.string(v);
        });
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SimpleTalent {
    pub talent_id: i32,
    pub current_rank: i32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ComplexTalent {
    pub talent_id: i32,
    pub current_rank: i32,
    pub max_rank: i32,
    pub level_offset: i32,
    pub levels_per_rank: i32,
    pub visual_order: i32,
    pub prereq_talent_ids: Vec<i32>,
    pub prereq_talent_ranks: Vec<i32>,
}

fn read_simple(r: &mut Reader) -> Result<SimpleTalent> {
    Ok(SimpleTalent {
        talent_id: r.i32()?,
        current_rank: r.i32()?,
    })
}
fn write_simple(w: &mut Writer, t: &SimpleTalent) {
    w.i32(t.talent_id);
    w.i32(t.current_rank);
}
fn read_complex(r: &mut Reader) -> Result<ComplexTalent> {
    Ok(ComplexTalent {
        talent_id: r.i32()?,
        current_rank: r.i32()?,
        max_rank: r.i32()?,
        level_offset: r.i32()?,
        levels_per_rank: r.i32()?,
        visual_order: r.i32()?,
        prereq_talent_ids: r.vec(|r| r.i32())?,
        prereq_talent_ranks: r.vec(|r| r.i32())?,
    })
}
fn write_complex(w: &mut Writer, t: &ComplexTalent) {
    w.i32(t.talent_id);
    w.i32(t.current_rank);
    w.i32(t.max_rank);
    w.i32(t.level_offset);
    w.i32(t.levels_per_rank);
    w.i32(t.visual_order);
    w.vec(&t.prereq_talent_ids, |w, v| w.i32(*v));
    w.vec(&t.prereq_talent_ranks, |w, v| w.i32(*v));
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ItemMod {
    pub item_id: i32,
    pub item_level: u8,
    pub manufacturer_id: i32,
    pub plot_conditional_id: i32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub item_id: i32,
    /// 0 = none, 1..=10 = I..X
    pub item_level: u8,
    pub manufacturer_id: i32,
    pub plot_conditional_id: i32,
    pub new_item: bool,
    pub junk: bool,
    pub attached_mods: Vec<ItemMod>,
}

fn read_item(r: &mut Reader) -> Result<Item> {
    Ok(Item {
        item_id: r.i32()?,
        item_level: r.u8()?,
        manufacturer_id: r.i32()?,
        plot_conditional_id: r.i32()?,
        new_item: r.bool()?,
        junk: r.bool()?,
        attached_mods: r.vec(|r| {
            Ok(ItemMod {
                item_id: r.i32()?,
                item_level: r.u8()?,
                manufacturer_id: r.i32()?,
                plot_conditional_id: r.i32()?,
            })
        })?,
    })
}
fn write_item(w: &mut Writer, i: &Item) {
    w.i32(i.item_id);
    w.u8(i.item_level);
    w.i32(i.manufacturer_id);
    w.i32(i.plot_conditional_id);
    w.bool(i.new_item);
    w.bool(i.junk);
    w.vec(&i.attached_mods, |w, m| {
        w.i32(m.item_id);
        w.u8(m.item_level);
        w.i32(m.manufacturer_id);
        w.i32(m.plot_conditional_id);
    });
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Inventory {
    pub equipment: Vec<Item>,
    pub quick_slots: Vec<Item>,
    pub inventory: Vec<Item>,
    pub buy_pack: Vec<Item>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Hotkey {
    pub pawn: i32,
    pub event: i32,
}

/// Class index as stored in the save.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Soldier = 0,
    Engineer = 1,
    Adept = 2,
    Infiltrator = 3,
    Sentinel = 4,
    Vanguard = 5,
}

impl Class {
    pub const ALL: [Class; 6] = [
        Class::Soldier,
        Class::Engineer,
        Class::Adept,
        Class::Infiltrator,
        Class::Sentinel,
        Class::Vanguard,
    ];

    pub fn from_u8(v: u8) -> Result<Self> {
        Class::ALL
            .get(v as usize)
            .copied()
            .ok_or_else(|| Error::Format(format!("unknown class {v}")))
    }

    pub fn label(self) -> &'static str {
        match self {
            Class::Soldier => "Soldier",
            Class::Engineer => "Engineer",
            Class::Adept => "Adept",
            Class::Infiltrator => "Infiltrator",
            Class::Sentinel => "Sentinel",
            Class::Vanguard => "Vanguard",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Player {
    pub is_female: bool,
    pub localized_class_name: i32,
    pub player_class: Class,
    pub level: i32,
    pub current_xp: f32,
    pub first_name: String,
    pub localized_last_name: i32,
    /// 0 none, 1 Spacer, 2 Colonist, 3 Earthborn
    pub origin: u8,
    /// 0 none, 1 Sole Survivor, 2 War Hero, 3 Ruthless
    pub notoriety: u8,
    pub specialization_bonus_id: i32,
    pub spectre_rank: u8,
    pub talent_points: i32,
    pub talent_pool_points: i32,
    pub mapped_talent: String,
    pub head_morph: Option<HeadMorph>,
    pub simple_talents: Vec<SimpleTalent>,
    pub complex_talents: Vec<ComplexTalent>,
    pub inventory: Inventory,
    pub credits: i32,
    pub medigel: i32,
    pub grenades: f32,
    pub omnigel: f32,
    pub face_code: String,
    pub armor_overridden: bool,
    pub auto_levelup_template_id: i32,
    pub health_per_level: f32,
    pub stability: f32,
    pub race: u8,
    pub toxic: f32,
    pub stamina: i32,
    pub focus: i32,
    pub precision: i32,
    pub coordination: i32,
    pub attribute_primary: u8,
    pub attribute_secondary: u8,
    pub skill_charm: f32,
    pub skill_intimidate: f32,
    pub skill_haggle: f32,
    pub health: f32,
    pub shield: f32,
    pub xp_level: i32,
    pub is_driving: bool,
    pub game_options: Vec<i32>,
    pub helmet_shown: bool,
    pub unknown: [u8; 5],
    pub last_power: String,
    pub health_max: f32,
    pub hotkeys: Vec<Hotkey>,
    pub primary_weapon: String,
    pub secondary_weapon: String,
}

impl Player {
    fn read(r: &mut Reader) -> Result<Self> {
        Ok(Self {
            is_female: r.bool()?,
            localized_class_name: r.i32()?,
            player_class: Class::from_u8(r.u8()?)?,
            level: r.i32()?,
            current_xp: r.f32()?,
            first_name: r.string()?,
            localized_last_name: r.i32()?,
            origin: r.u8()?,
            notoriety: r.u8()?,
            specialization_bonus_id: r.i32()?,
            spectre_rank: r.u8()?,
            talent_points: r.i32()?,
            talent_pool_points: r.i32()?,
            mapped_talent: r.string()?,
            head_morph: r.option(HeadMorph::read)?,
            simple_talents: r.vec(read_simple)?,
            complex_talents: r.vec(read_complex)?,
            inventory: Inventory {
                equipment: r.vec(read_item)?,
                quick_slots: r.vec(read_item)?,
                inventory: r.vec(read_item)?,
                buy_pack: r.vec(read_item)?,
            },
            credits: r.i32()?,
            medigel: r.i32()?,
            grenades: r.f32()?,
            omnigel: r.f32()?,
            face_code: r.string()?,
            armor_overridden: r.bool()?,
            auto_levelup_template_id: r.i32()?,
            health_per_level: r.f32()?,
            stability: r.f32()?,
            race: r.u8()?,
            toxic: r.f32()?,
            stamina: r.i32()?,
            focus: r.i32()?,
            precision: r.i32()?,
            coordination: r.i32()?,
            attribute_primary: r.u8()?,
            attribute_secondary: r.u8()?,
            skill_charm: r.f32()?,
            skill_intimidate: r.f32()?,
            skill_haggle: r.f32()?,
            health: r.f32()?,
            shield: r.f32()?,
            xp_level: r.i32()?,
            is_driving: r.bool()?,
            game_options: r.vec(|r| r.i32())?,
            helmet_shown: r.bool()?,
            unknown: r.bytes(5)?.try_into().unwrap(),
            last_power: r.string()?,
            health_max: r.f32()?,
            hotkeys: r.vec(|r| {
                Ok(Hotkey {
                    pawn: r.i32()?,
                    event: r.i32()?,
                })
            })?,
            primary_weapon: r.string()?,
            secondary_weapon: r.string()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.bool(self.is_female);
        w.i32(self.localized_class_name);
        w.u8(self.player_class as u8);
        w.i32(self.level);
        w.f32(self.current_xp);
        w.string(&self.first_name);
        w.i32(self.localized_last_name);
        w.u8(self.origin);
        w.u8(self.notoriety);
        w.i32(self.specialization_bonus_id);
        w.u8(self.spectre_rank);
        w.i32(self.talent_points);
        w.i32(self.talent_pool_points);
        w.string(&self.mapped_talent);
        w.option(&self.head_morph, |w, h| h.write(w));
        w.vec(&self.simple_talents, write_simple);
        w.vec(&self.complex_talents, write_complex);
        for list in [
            &self.inventory.equipment,
            &self.inventory.quick_slots,
            &self.inventory.inventory,
            &self.inventory.buy_pack,
        ] {
            w.vec(list, write_item);
        }
        w.i32(self.credits);
        w.i32(self.medigel);
        w.f32(self.grenades);
        w.f32(self.omnigel);
        w.string(&self.face_code);
        w.bool(self.armor_overridden);
        w.i32(self.auto_levelup_template_id);
        w.f32(self.health_per_level);
        w.f32(self.stability);
        w.u8(self.race);
        w.f32(self.toxic);
        w.i32(self.stamina);
        w.i32(self.focus);
        w.i32(self.precision);
        w.i32(self.coordination);
        w.u8(self.attribute_primary);
        w.u8(self.attribute_secondary);
        w.f32(self.skill_charm);
        w.f32(self.skill_intimidate);
        w.f32(self.skill_haggle);
        w.f32(self.health);
        w.f32(self.shield);
        w.i32(self.xp_level);
        w.bool(self.is_driving);
        w.vec(&self.game_options, |w, v| w.i32(*v));
        w.bool(self.helmet_shown);
        w.bytes(&self.unknown);
        w.string(&self.last_power);
        w.f32(self.health_max);
        w.vec(&self.hotkeys, |w, h| {
            w.i32(h.pawn);
            w.i32(h.event);
        });
        w.string(&self.primary_weapon);
        w.string(&self.secondary_weapon);
    }
}

/// Decompressed body of an LE1 save.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SaveData {
    pub version: i32,
    pub character_id: String,
    pub created_date: TimeStamp,
    pub plot: PlotTable,
    pub journal: Journal,
    pub codex: Codex,
    pub timestamp: TimeStamp,
    pub seconds_played: i32,
    pub player: Player,
    pub base_level_name: String,
    pub map_name: String,
    pub parent_map_name: String,
    pub location: Vector,
    pub rotation: Rotator,
    /// Squad members. Empty in a character export. Kept as raw bytes (count included)
    /// because the generator never writes squad data.
    pub squad_raw: Vec<u8>,
    pub display_name: String,
    pub file_name: String,
    /// Career saves only: the world state that a character export omits.
    pub trailing: Vec<u8>,
}

impl SaveData {
    pub fn is_export(&self) -> bool {
        self.trailing.is_empty()
    }

    pub fn read(bytes: &[u8]) -> Result<Self> {
        let mut r = Reader::new(bytes);
        let version = r.i32()?;
        if version != SAVE_VERSION {
            return Err(Error::Format(format!(
                "save version {version} is not supported (LE1 saves are version {SAVE_VERSION}; patch the game)"
            )));
        }
        let character_id = r.string()?;
        let created_date = TimeStamp::read(&mut r)?;
        let plot = PlotTable::read(&mut r)?;
        let journal = Journal::read(&mut r)?;
        let codex = Codex::read(&mut r)?;
        let timestamp = TimeStamp::read(&mut r)?;
        let seconds_played = r.i32()?;
        let player = Player::read(&mut r)?;
        let base_level_name = r.string()?;
        let map_name = r.string()?;
        let parent_map_name = r.string()?;
        let location = Vector::read(&mut r)?;
        let rotation = Rotator::read(&mut r)?;
        let squad_start = r.pos();
        skip_squad(&mut r)?;
        let squad_raw = bytes[squad_start..r.pos()].to_vec();
        let display_name = r.string()?;
        let file_name = r.string()?;
        let trailing = r.remaining().to_vec();
        Ok(Self {
            version,
            character_id,
            created_date,
            plot,
            journal,
            codex,
            timestamp,
            seconds_played,
            player,
            base_level_name,
            map_name,
            parent_map_name,
            location,
            rotation,
            squad_raw,
            display_name,
            file_name,
            trailing,
        })
    }

    pub fn write(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.i32(self.version);
        w.string(&self.character_id);
        self.created_date.write(&mut w);
        self.plot.write(&mut w);
        self.journal.write(&mut w);
        self.codex.write(&mut w);
        self.timestamp.write(&mut w);
        w.i32(self.seconds_played);
        self.player.write(&mut w);
        w.string(&self.base_level_name);
        w.string(&self.map_name);
        w.string(&self.parent_map_name);
        self.location.write(&mut w);
        self.rotation.write(&mut w);
        if self.squad_raw.is_empty() {
            w.count(0);
        } else {
            w.bytes(&self.squad_raw);
        }
        w.string(&self.display_name);
        w.string(&self.file_name);
        w.bytes(&self.trailing);
        w.buf
    }
}

/// Walks the squad array (Henchman records) without keeping it.
fn skip_squad(r: &mut Reader) -> Result<()> {
    let n = r.count()?;
    for _ in 0..n {
        r.string()?; // tag
        r.vec(read_simple)?;
        r.vec(read_complex)?;
        r.vec(read_item)?; // equipment
        r.vec(read_item)?; // quick slots
        r.i32()?; // talent_points
        r.i32()?; // talent_pool_points
        r.i32()?; // auto_levelup_template_id
        r.i32()?; // localized_last_name
        r.i32()?; // localized_class_name
        r.u8()?; // class_base
        r.f32()?; // health_per_level
        r.f32()?; // stability
        r.u8()?; // gender
        r.u8()?; // race
        r.f32()?; // toxic
        for _ in 0..4 {
            r.i32()?; // stamina, focus, precision, coordination
        }
        r.u8()?;
        r.u8()?; // attribute primary/secondary
        r.f32()?; // health
        r.f32()?; // shield
        r.i32()?; // level
        r.bool()?; // helmet_shown
        r.u8()?; // current_quick_slot
        r.f32()?; // health_max
    }
    Ok(())
}
