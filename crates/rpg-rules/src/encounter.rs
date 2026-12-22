//! A small set of portable actions. The host resolves a reachable placement
//! from its own map before calling interact. No client supplies an outcome.
use crate::{
    actor,
    behavior::{self, Output, OutputPort, Wire},
    inventory, spell,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Id = u32;

/// Placement IDs are unique within a project, independent of map order and art.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub placement: Id,
    pub behavior: Id,
}

mod definitions;
mod equipment;
pub use equipment::*;
mod properties;
pub use properties::*;
mod engine;
pub use definitions::*;
pub use engine::*;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Owner {
    Actor(Id),
    Item(Id),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Behavior {
    pub owner: Option<Owner>,
    pub prompt: String,
    pub speaker: Option<Id>,
    pub events: BTreeMap<Trigger, EventGraph>,
}

impl Behavior {
    pub fn steps(&self) -> impl Iterator<Item = &Step> {
        self.events.values().flat_map(|event| event.nodes.values())
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        self.events.values().try_for_each(EventGraph::validate)
    }
}

/// The owning map key is the trigger. Node zero is its implicit start card.
/// All step IDs, connections and coordinates are local to this graph.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventGraph {
    #[serde(default)]
    pub settings: BTreeMap<Id, Settings>,
    pub nodes: BTreeMap<Id, Step>,
    pub wires: Vec<Wire>,
    #[serde(default)]
    pub positions: BTreeMap<Id, [i32; 2]>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    Op(Operation),
    Say(String),
    HasItem { item: Id },
    GiveItem { item: Id, count: u32 },
    TakeItem { item: Id },
    Cast { spell: Id },
    DrainHealth { amount: u32 },
    Unlock,
}
impl Step {
    pub fn item_id(&self) -> Option<Id> {
        match self {
            Self::HasItem { item } | Self::GiveItem { item, .. } | Self::TakeItem { item } => {
                Some(*item)
            }
            Self::Op(Operation {
                kind: Kind::Used | Kind::Missing | Kind::Shop,
                value,
                ..
            }) => Some(*value as Id),
            _ => None,
        }
    }
}
impl EventGraph {
    pub fn outputs(&self, id: Id) -> &'static [Output] {
        match self.nodes.get(&id) {
            Some(Step::HasItem { .. }) => &[Output::Yes, Output::No],
            Some(Step::Op(op)) if op.kind.branch() => &[Output::Yes, Output::No],
            Some(Step::Unlock) => &[],
            _ => &[Output::Next],
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self
            .positions
            .keys()
            .chain(self.settings.keys())
            .any(|id| *id != 0 && !self.nodes.contains_key(id))
        {
            return Err("Unknown card position");
        }
        if self.nodes.is_empty() && self.wires.is_empty() {
            return Ok(());
        }
        behavior::validate(0, self.nodes.keys().copied(), &self.wires, |id| {
            self.outputs(id)
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    #[serde(default)]
    pub catalogs: Catalogs,
    pub player: Id,
    pub actors: BTreeMap<Id, Actor>,
    pub items: BTreeMap<Id, Item>,
    pub spells: BTreeMap<Id, Spell>,
    pub behaviors: BTreeMap<Id, Behavior>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Message(String),
    Unlock,
    Empty,
}
impl Rules {
    pub fn valid(&self) -> bool {
        !self.actors.contains_key(&0)
            && !self.items.contains_key(&0)
            && !self.spells.contains_key(&0)
            && !self.behaviors.contains_key(&0)
            && self.actors.contains_key(&self.player)
            && self.catalogs.presets.len() <= Appearance::MAX_PRESETS
            && self.catalogs.presets.iter().all(|(name, look)| {
                !name.trim().is_empty()
                    && name.chars().count() <= Appearance::MAX_NAME
                    && look.valid()
            })
            && self.actors.values().all(|a| {
                a.inventory
                    .iter()
                    .all(|(i, n)| *n > 0 && self.items.contains_key(i))
                    && a.profile.appearance.valid()
                    && (!a.profile.humanoid || a.profile.loadout.is_some())
                    && a.profile
                        .loadout
                        .is_none_or(|v| v.valid(self, &a.inventory))
                    && a.spells.iter().all(|s| self.spells.contains_key(s))
            })
            && self.items.iter().all(|(i, item)| {
                item.goods
                    .gear
                    .is_none_or(|g| item.kind.models().contains(&g))
                    && item
                        .goods
                        .recipe
                        .iter()
                        .all(|(k, n)| k != i && *n > 0 && self.items.contains_key(k))
            })
            && self
                .actors
                .values()
                .all(|a| a.profile.loot == 0 || self.items.contains_key(&a.profile.loot))
            && self.spells.values().all(|s| {
                (s.destination == 0 || self.catalogs.locations.contains_key(&s.destination))
                    && (1..=5).contains(&s.level)
                    && s.power > 0
                    && s.reagents
                        .iter()
                        .all(|(i, n)| *n > 0 && self.items.contains_key(i))
            })
            && self.behaviors.values().all(|b| {
                b.owner.as_ref().is_none_or(|owner| match owner {
                    Owner::Actor(id) => self.actors.contains_key(id),
                    Owner::Item(id) => self.items.contains_key(id),
                }) && b.speaker.is_none_or(|id| self.actors.contains_key(&id))
                    && b.validate().is_ok()
                    && b.events.values().all(|g| {
                        g.settings.values().all(|s| {
                            (s.item == 0 || self.items.contains_key(&s.item))
                                && (s.location == 0
                                    || self.catalogs.locations.contains_key(&s.location))
                                && (s.cue == 0 || self.catalogs.sounds.contains_key(&s.cue))
                        })
                    })
                    && b.steps().all(|s| match s {
                        Step::GiveItem { item, count } => {
                            *count != 0 && self.items.contains_key(item)
                        }
                        Step::HasItem { item } | Step::TakeItem { item } => {
                            self.items.contains_key(item)
                        }
                        Step::Cast { spell } => self.spells.contains_key(spell),
                        Step::Op(op) => op.valid(self),
                        _ => true,
                    })
            })
    }

    pub fn spawn(&self) -> Option<Player> {
        let actor = self.actors.get(&self.player)?;
        Some(Player {
            actor: self.player,
            equipped: actor.profile.loadout.unwrap_or_default(),
            skills: actor.profile.skills.clone(),
            hp: actor::max_hp(0),
            mp: actor.attributes[2].into(),
            xp: 0,
            inventory: actor.inventory.clone(),
            spells: actor.spells.clone(),
            gold: actor.gold,
            ..Player::default()
        })
    }
}
