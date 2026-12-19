//! Definition IDs and icon IDs are resolved by the project, independently of names.
use super::*;
macro_rules! choices {
    ($name:ident, $($id:ident => $label:literal),+ $(,)?) => {
        #[derive(Clone,Copy,Debug,Eq,PartialEq,Ord,PartialOrd,Serialize,Deserialize)]
        pub enum $name { $($id),+ }
        impl $name {
            pub const ALL:&'static [Self]=&[$(Self::$id),+];
            pub fn label(self)->&'static str {match self {$(Self::$id=>$label),+}}
        }
    };
}

choices!(Reaction,
    Neutral => "Neutral",
    Friendly => "Friendly",
    Hostile => "Hostile"
);
choices!(Routine,
    Stationary => "Stay put",
    Guard => "Stand guard",
    Wander => "Wander"
);
choices!(ItemKind,
    Key => "Key",
    Weapon => "Melee weapon",
    Ranged => "Ranged weapon",
    Armor => "Armor",
    Food => "Food",
    Potion => "Healing potion",
    Mana => "Mana potion",
    Torch => "Light source",
    Misc => "Miscellaneous"
);
choices!(Magic,
    Heal => "Heal",
    Mana => "Restore mana",
    Light => "Light",
    Shield => "Shield",
    Strike => "Magic damage",
    Unlock => "Unlock door",
    Recall => "Recall to start"
);
choices!(Trigger,
    Interact => "On Interact",
    Start => "On Start",
    Enter => "On Enter",
    UseItem => "On Use Item",
    Talk => "On Talk",
    Turn => "On Step",
    Attack => "On Attack",
    Defeated => "On Defeated",
    Death => "On Death",
    Resurrection => "On Revival",
    Look => "On Look",
    Search => "On Search",
    Pick => "On Pick",
    Change => "On Change"
);
choices!(Kind,
    Choice => "Ask yes / no",
    Active => "Quest active",
    Complete => "Quest complete",
    Always => "Always",
    Missing => "Missing item",
    Used => "Used item",
    Chance => "Chance",
    Hours => "Time range",
    Time => "Time of day",
    Reaction => "Reaction is",
    Flag => "Flag set",
    Attribute => "Attribute test",
    Property => "Property test",
    Open => "Open door",
    Blocking => "Set blocking",
    Hide => "Hide object",
    Damage => "Deal damage",
    Guard => "Stand guard",
    Wander => "Wander",
    Stay => "Stay put",
    SetReaction => "Set reaction",
    Set => "Set flag",
    Clear => "Clear flag",
    Start => "Start quest",
    Update => "Update quest",
    Finish => "Complete quest",
    Modify => "Modify property",
    Xp => "Award XP",
    Gold => "Award gold",
    Shop => "Stock shop",
    Healer => "Healer",
    Teach => "Teach spell",
    Travel => "Travel",
    Walk => "Walk to",
    Win => "Finish adventure",
    Quake => "Earthquake",
    Sound => "Play sound",
    Tint => "Color FX",
    Reset => "Clear color FX"
);
impl Kind {
    pub fn branch(self) -> bool {
        matches!(
            self,
            Self::Choice
                | Self::Active
                | Self::Complete
                | Self::Always
                | Self::Used
                | Self::Missing
                | Self::Chance
                | Self::Hours
                | Self::Time
                | Self::Reaction
                | Self::Flag
                | Self::Attribute
                | Self::Property
        )
    }
}
/// Key is a quest, flag, property or question. Value is the primary operand
/// (including project IDs). Extra supplies a range end, axis or second coordinate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub kind: Kind,
    pub key: String,
    pub value: i32,
    pub extra: i32,
}
impl Operation {
    pub fn valid(&self, rules: &Rules) -> bool {
        use Kind::*;
        let v = self.value;
        match self.kind {
            Choice | Active | Complete | Flag | Property | Set | Clear | Start | Update
            | Finish | Modify => !self.key.trim().is_empty(),
            Used | Missing | Shop => rules.items.contains_key(&(v as Id)),
            Teach => rules.spells.contains_key(&(v as Id)),
            Chance => (0..=100).contains(&v),
            Hours => (0..24).contains(&v) && (0..24).contains(&self.extra),
            Time | Reaction | SetReaction | Sound => (0..3).contains(&v),
            Tint => (0..4).contains(&v),
            Attribute => (0..3).contains(&self.extra) && v >= 0,
            Blocking => (0..2).contains(&v),
            Damage | Gold | Xp | Healer => v >= 0,
            Travel => v != 0,
            _ => true,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub icon: Id,
    pub kind: ItemKind,
    pub power: u32,
    pub price: u32,
}
impl std::fmt::Display for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.name.fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actor {
    pub name: String,
    pub icon: Id,
    pub attributes: [u8; 3],
    pub spells: BTreeSet<Id>,
    pub inventory: BTreeMap<Id, usize>,
    pub gold: u32,
    pub reward: u32,
    pub reaction: Reaction,
    pub routine: Routine,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spell {
    pub name: String,
    pub icon: Id,
    pub mana: u32,
    pub level: u32,
    pub reagents: BTreeMap<Id, u32>,
    pub effect: Magic,
    pub power: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub actor: Id,
    pub hp: u32,
    pub mp: u32,
    pub xp: u32,
    pub gold: u32,
    pub inventory: BTreeMap<Id, usize>,
    pub spells: BTreeSet<Id>,
    pub weapon: Option<Id>,
    pub armor: Option<Id>,
    pub light: u32,
    pub shield: u32,
    /// Rewards belong to a player even on a shared map.
    pub milestones: BTreeSet<(Id, Trigger, Id)>,
    pub flags: BTreeSet<String>,
    pub properties: BTreeMap<String, i32>,
    pub quests: BTreeMap<String, u32>,
    pub completed: BTreeSet<String>,
    pub won: bool,
    pub tint: Option<u8>,
}
impl Player {
    pub fn remove(&mut self, item: Id, amount: usize) -> Result<(), Error> {
        inventory::take(&mut self.inventory, &item, amount)
            .map_err(|_| Error::MissingItem(item))?;
        if !self.inventory.contains_key(&item) {
            if self.weapon == Some(item) {
                self.weapon = None;
            }
            if self.armor == Some(item) {
                self.armor = None;
            }
        }
        Ok(())
    }
    pub fn damage(&mut self, amount: u32) {
        let absorbed = amount.min(self.shield);
        self.shield -= absorbed;
        self.hp = self.hp.saturating_sub(amount - absorbed);
    }
}

/// Mutable shared placement state. Checkpoint with all player records.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fixtures {
    pub claimed: BTreeSet<Id>,
    pub unlocked: BTreeSet<Id>,
    pub hidden: BTreeSet<Id>,
    pub blocking: BTreeMap<Id, bool>,
    pub reactions: BTreeMap<Id, Reaction>,
    pub routines: BTreeMap<Id, Routine>,
    pub hp: BTreeMap<Id, u32>,
}
