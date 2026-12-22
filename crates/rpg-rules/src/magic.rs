//! Reusable spell presets and editable effects. Projects choose which presets
//! to expose, how to identify a spell, and how to resolve targets in their world.
use serde::{Deserialize, Serialize};

pub const DART_COST: u32 = 3;
pub const DART_DAMAGE: u32 = 5;
pub const DART_RANGE: u32 = 3;
pub const HEAL_HP: u32 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    Immediate,
    Party,
    Tile,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum MemberSpell {
    Heal(u32),
    Wake,
    Cleanse,
    Invisible(u32),
    Revive,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum EnemySpell {
    Sleep,
    Poison,
    Charm,
    Confuse,
    Fear,
    Shrink,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum FieldKind {
    Energy,
    Fire,
    Poison,
    Sleep,
    Barrier,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Ally {
    Animal,
    Swarm,
    Guardian,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum SpellEffect {
    Script(Aim),
    Dart,
    Member(MemberSpell),
    Strike {
        damage: u32,
        radius: u32,
    },
    Drain(u32),
    BanishUndead {
        damage: u32,
        radius: u32,
        turns: u32,
    },
    Condition(EnemySpell, u32, u32),
    Field(FieldKind, u32),
    Dispel,
    Expose(u32),
    Light(u32),
    Ward(u32),
    Haste,
    TimeStop(u32),
    Nullify,
    Blink,
    Unlock,
    Seal,
    Unseal,
    Travel,
    Wind,
    Locate,
    Survey(u32),
    XRay(u32),
    Food,
    Summon {
        ally: Ally,
        damage: u32,
        count: u32,
        turns: u32,
    },
    Clone {
        damage: u32,
        turns: u32,
    },
    Vanish,
}

impl SpellEffect {
    pub fn target(self) -> Target {
        use SpellEffect::*;
        match self {
            Script(Aim::Party) | Member(_) => Target::Party,
            Script(Aim::Enemy | Aim::Tile) => Target::Tile,
            Dart
            | Strike { .. }
            | Drain(_)
            | Condition(..)
            | Field(..)
            | Dispel
            | Blink
            | Unlock
            | Seal
            | Unseal
            | Wind
            | Vanish => Target::Tile,
            _ => Target::Immediate,
        }
    }

    pub fn range(self) -> Option<u32> {
        use SpellEffect::*;
        Some(match self {
            Dart => DART_RANGE,
            Unlock | Seal | Unseal | Vanish | Wind => 1,
            Blink => 6,
            _ if self.target() == Target::Tile => 5,
            _ => return None,
        })
    }

    pub fn targets_foes(self) -> bool {
        matches!(
            self,
            Self::Script(Aim::Enemy)
                | Self::Dart
                | Self::Strike { .. }
                | Self::Drain(_)
                | Self::Condition(..)
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Aim {
    #[default]
    Immediate,
    Party,
    Enemy,
    Tile,
}
impl Aim {
    pub fn label(self) -> &'static str {
        match self {
            Self::Immediate => "Immediate",
            Self::Party => "Party member",
            Self::Enemy => "Enemy",
            Self::Tile => "Map tile",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Immediate => Self::Party,
            Self::Party => Self::Enemy,
            Self::Enemy => Self::Tile,
            Self::Tile => Self::Immediate,
        }
    }
}

/// Use ordinary graph actions for effects also available outside spellcasting.
/// The host supplies the item ID for food and the location ID for travel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InitialAction {
    Damage(u32),
    HealTarget(u32),
    CleanseTarget,
    GiveFood,
    Travel,
    Magic(SpellEffect),
}

use SpellEffect::*;

impl SpellEffect {
    pub const fn initial_action(self) -> Option<InitialAction> {
        Some(match self {
            Script(_) => return None,
            Dart => InitialAction::Damage(DART_DAMAGE),
            Member(MemberSpell::Heal(n)) => InitialAction::HealTarget(n),
            Member(MemberSpell::Cleanse) => InitialAction::CleanseTarget,
            Food => InitialAction::GiveFood,
            Travel => InitialAction::Travel,
            effect => InitialAction::Magic(effect),
        })
    }

    pub const fn label(self) -> &'static str {
        match self {
            Member(MemberSpell::Wake) => "Wake target",
            Member(MemberSpell::Revive) => "Revive target",
            Member(MemberSpell::Invisible(_)) => "Conceal target",
            Strike { .. } => "Damage area",
            Drain(_) => "Drain health",
            Condition(kind, ..) => match kind {
                EnemySpell::Sleep => "Put to sleep",
                EnemySpell::Charm => "Charm enemies",
                EnemySpell::Poison => "Poison enemies",
                EnemySpell::Shrink => "Turn into rat",
                EnemySpell::Confuse => "Confuse enemies",
                EnemySpell::Fear => "Frighten enemies",
            },
            Field(kind, _) => match kind {
                FieldKind::Energy => "Energy field",
                FieldKind::Fire => "Fire wall",
                FieldKind::Poison => "Poison wall",
                FieldKind::Sleep => "Sleep wall",
                FieldKind::Barrier => "Magic barrier",
            },
            Summon { ally, .. } => match ally {
                Ally::Animal => "Summon animal",
                Ally::Swarm => "Summon swarm",
                Ally::Guardian => "Summon guardian",
            },
            Clone { .. } => "Mirror caster",
            BanishUndead { .. } => "Turn undead",
            Dispel => "Dispel field",
            Expose(_) => "Reveal enemies",
            Light(_) => "Light area",
            Ward(_) => "Protect party",
            Haste => "Extra action",
            TimeStop(_) => "Stop time",
            Nullify => "Dispel magic",
            Blink => "Blink to tile",
            Unlock => "Unlock door",
            Seal => "Seal door",
            Unseal => "Break seal",
            Wind => "Push ship",
            Locate => "Locate party",
            Survey(_) => "Scout map",
            XRay(_) => "True sight",
            Vanish => "Vanish prop",
            Script(_) | Member(_) | Dart | Food | Travel => "Invalid magic action",
        }
    }

    pub fn allowed(self, target: Self) -> bool {
        !matches!(
            self,
            Script(_) | Member(MemberSpell::Heal(_) | MemberSpell::Cleanse) | Dart | Food | Travel
        ) && self.target() == target.target()
            && self.targets_foes() == target.targets_foes()
    }

    pub fn templates(self) -> impl Iterator<Item = Self> {
        let mut seen = std::collections::BTreeSet::new();
        Preset::ALL.iter().filter_map(move |s| {
            let effect = s.effect();
            (effect.allowed(self) && seen.insert(effect.label())).then_some(effect)
        })
    }

    // Name, editable value, lower and upper bound. No textual parameters
    // need to be parsed by the player or the project validator.
    pub fn settings(&mut self) -> Vec<(&'static str, &mut u32, u32, u32)> {
        let damage = |v| ("Damage", v, 1, 65535);
        let turns = |v| ("Turns", v, 1, 999);
        let radius = |v| ("Radius", v, 0, 32);
        match self {
            Strike {
                damage: d,
                radius: r,
            } => vec![damage(d), radius(r)],
            BanishUndead {
                damage: d,
                radius: r,
                turns: t,
            } => vec![damage(d), radius(r), turns(t)],
            Condition(_, r, t) => vec![turns(t), radius(r)],
            Field(_, t)
            | Light(t)
            | Ward(t)
            | TimeStop(t)
            | XRay(t)
            | Survey(t)
            | Member(MemberSpell::Invisible(t)) => vec![turns(t)],
            Drain(d) => vec![damage(d)],
            Summon {
                damage: d,
                count,
                turns: t,
                ..
            } => vec![damage(d), ("Count", count, 1, 8), turns(t)],
            Clone {
                damage: d,
                turns: t,
            } => vec![damage(d), turns(t)],
            Expose(r) => vec![radius(r)],
            _ => Vec::new(),
        }
    }

    pub fn valid(mut self) -> bool {
        self.settings()
            .into_iter()
            .all(|(_, v, min, max)| (min..=max).contains(v))
    }

    pub fn summary(mut self) -> String {
        let mut summary = self.label().to_string();
        for (label, value, _, _) in self.settings() {
            summary.push_str(&format!(" · {label} {value}"));
        }
        summary
    }
}

macro_rules! presets {
    ($( $id:ident, $name:literal, $mana:expr, $level:literal, $effect:expr; )+) => {
        /// Optional starting values, independent of artwork and project IDs.
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
        pub enum Preset { $( $id ),+ }

        impl Preset {
            pub const ALL: &'static [Self] = &[$(Self::$id),+];
            pub const fn name(self) -> &'static str {
                match self { $(Self::$id => $name),+ }
            }
            pub const fn effect(self) -> SpellEffect {
                match self { $(Self::$id => $effect),+ }
            }
            pub const fn mana(self) -> u32 {
                match self { $(Self::$id => $mana),+ }
            }
            pub const fn level(self) -> u32 {
                match self { $(Self::$id => $level),+ }
            }
        }
    };
}

presets! {
    MagicDart, "Magic Dart", DART_COST, 1, Dart;
    Heal, "Heal", 4, 1, Member(MemberSpell::Heal(HEAL_HP));
    Awaken, "Awaken", 2, 1, Member(MemberSpell::Wake);
    CurePoison, "Cure Poison", 3, 1, Member(MemberSpell::Cleanse);
    Light, "Light", 2, 1, Light(12);
    Vanish, "Vanish", 4, 1, Vanish;
    Unlock, "Unlock", 4, 1, Unlock;
    TurnUndead, "Turn Undead", 5, 1, BanishUndead { damage:8,radius:5,turns:3 };
    Locate, "Locate", 2, 1, Locate;
    SummonAnimal, "Summon Animal", 5, 1, Summon { ally: Ally::Animal, damage: 3, count: 1, turns:6 };
    ChangeWind, "Wind Gust", 3, 1, Wind;
    ConjureFood, "Conjure Food", 3, 1, Food;
    FireWall, "Wall of Fire", 7, 2, Field(FieldKind::Fire,6);
    PoisonWall, "Wall of Poison", 7, 2, Field(FieldKind::Poison,6);
    Blink, "Blink", 5, 2, Blink;
    SleepWall, "Wall of Sleep", 7, 2, Field(FieldKind::Sleep,6);
    Fireball, "Fireball", 6, 2, Strike { damage: 12, radius: 0 };
    GreatLight, "Greater Light", 5, 2, Light(36);
    IceBolt, "Ice Bolt", 7, 2, Strike { damage: 16, radius: 0 };
    EnergyField, "Energy Field", 6, 2, Field(FieldKind::Energy,6);
    DispelField, "Dispel Field", 4, 2, Dispel;
    Descend, "Descend", 5, 2, Travel;
    Protection, "Protection", 6, 2, Ward(6);
    Barrier, "Barrier", 9, 2, Field(FieldKind::Barrier,6);
    Ascend, "Ascend", 5, 2, Travel;
    Reveal, "Reveal", 4, 2, Expose(8);
    SealDoor, "Seal Door", 6, 3, Seal;
    InsectSwarm, "Insect Swarm", 9, 3, Summon { ally: Ally::Swarm, damage: 2, count: 4, turns:6 };
    BreakSeal, "Break Seal", 6, 3, Unseal;
    Sleep, "Sleep", 6, 3, Condition(EnemySpell::Sleep, 0, 3);
    Quickness, "Quickness", 8, 3, Haste;
    GreatHeal, "Greater Heal", 9, 3, Member(MemberSpell::Heal(24));
    Charm, "Charm", 9, 3, Condition(EnemySpell::Charm, 0, 4);
    Nullify, "Nullify Magic", 8, 3, Nullify;
    Tremor, "Tremor", 11, 3, Strike { damage: 13, radius: 3 };
    Confuse, "Confusion", 8, 3, Condition(EnemySpell::Confuse, 0, 3);
    XRay, "True Sight", 6, 3, XRay(5);
    RatForm, "Rat Form", 9, 3, Condition(EnemySpell::Shrink, 0, 4);
    PoisonWind, "Poison Wind", 11, 4, Condition(EnemySpell::Poison, 2, 5);
    Fear, "Fear", 8, 4, Condition(EnemySpell::Fear, 2, 3);
    Peer, "Scout Map", 7, 4, Survey(4);
    Clone, "Mirror Ally", 11, 4, Clone { damage:5,turns:6 };
    Invisibility, "Invisibility", 9, 4, Member(MemberSpell::Invisible(5));
    DeathBolt, "Death Bolt", 14, 4, Drain(40);
    Jinx, "Jinx", 12, 4, Condition(EnemySpell::Charm, 2, 4);
    Escape, "Escape", 9, 4, Travel;
    TimeStop, "Time Stop", 16, 5, TimeStop(3);
    FlameWind, "Flame Wind", 14, 5, Strike { damage: 20, radius: 2 };
    Resurrect, "Revive", 16, 5, Member(MemberSpell::Revive);
    EnergyBurst, "Energy Burst", 17, 5, Strike { damage: 24, radius: 2 };
    GreaterSummon, "Summon Guardian", 15, 5, Summon { ally: Ally::Guardian, damage: 9, count: 1, turns:6 };
    GateTravel, "Gate Travel", 16, 5, Travel;
}

// Timed party effects are independent of map geometry and graphics.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct PartyMagic {
    pub light_until: u64,
    pub ward_until: u64,
    pub stop_until: u64,
    pub survey_until: u64,
    pub xray_until: u64,
    pub haste: Option<(usize, bool)>,
}

impl PartyMagic {
    /// Apply a timed party effect. Light and survey last through the final
    /// exploration turn. Combat effects include the cast's enemy response.
    pub fn apply(&mut self, effect: SpellEffect, turn: u64, active_member: usize) -> bool {
        match effect {
            Light(turns) => self.light_until = turn.saturating_add(u64::from(turns) + 1),
            Ward(turns) => self.ward_until = turn.saturating_add(u64::from(turns)),
            Haste => self.haste = Some((active_member, false)),
            TimeStop(turns) => self.stop_until = turn.saturating_add(u64::from(turns)),
            XRay(turns) => self.xray_until = turn.saturating_add(u64::from(turns)),
            Survey(turns) => self.survey_until = turn.saturating_add(u64::from(turns) + 1),
            _ => return false,
        }
        true
    }
}
