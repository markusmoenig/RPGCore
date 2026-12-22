//! Values are read against an explicit character and world snapshot.
use super::*;

macro_rules! options {
    ($ty:ident, $first:ident => $name:literal, $($key:ident => $text:literal),* $(,)?) => {
        #[derive(Clone,Copy,Debug,Default,Eq,PartialEq,Ord,PartialOrd,Serialize,Deserialize)]
        pub enum $ty { #[default] $first, $($key),* }
        impl $ty {
            pub const ALL: &'static [Self] = &[Self::$first,$(Self::$key),*];
            pub fn label(self)-> &'static str { match self { Self::$first=>$name,$(Self::$key=>$text),* } }
            pub fn shift(&mut self,d:i32) {
                let i=Self::ALL.iter().position(|v|v==self).unwrap();
                *self=Self::ALL[(i as i32+d).rem_euclid(Self::ALL.len() as i32) as usize];
            }
        }
    }
}
options!(Key,
    Variable => "Variable",
    Health => "Health",
    Percent => "Health %",
    Mana => "Mana",
    ManaPercent => "Mana %",
    Gold => "Gold",
    Xp => "XP",
    Level => "Level",
    Strength => "Strength",
    Dexterity => "Dexterity",
    Intelligence => "Intelligence",
    Flag => "Flag",
    Count => "Item count",
    Equipped => "Equipped",
    Minute => "Minute of day", Rain=>"Rain %",Fog=>"Fog %",Storm=>"Storm %",
    Poison => "Poisoned",
    Sleep => "Asleep",
    Invisible => "Invisible",
    Shield => "Shield",
    Light => "Light",
    Stage => "Quest stage",
    Skill => "Skill",
    Disposition => "Alignment"
);
options!(Compare,
    AtLeast => "At least",
    Above => "Above",
    Below => "Below",
    AtMost => "At most",
    Equal => "Equals",
    Different => "Not equal"
);
options!(Edge,
    Changes => "Changes",
    Increases => "Increases",
    Decreases => "Decreases",
    Falls => "Falls below",
    Rises => "Rises above",
    Becomes => "Becomes"
);
options!(Mutation,
    Add => "Add",
    Set => "Set",
    Subtract => "Subtract"
);
options!(Station,
    Hand => "By hand",
    Mill => "Millstone",
    Stove => "Stove",
    Churn => "Butter churn",
    Wheel => "Spinning wheel",
    Loom => "Loom",
    Bench => "Workbench",
    Anvil => "Anvil",
    Alchemy => "Alchemy"
);
options!(Alignment,
    Neutral => "Neutral",
    Good => "Good",
    Evil => "Evil"
);
options!(Condition,
    Poison => "Poison",
    Sleep => "Sleep",
    Invisible => "Invisible",
    Fear => "Fear",
    Confused => "Confused",
    Charm => "Charm",
    Haste => "Haste",
    Frozen => "Frozen",Rat=>"Rat form",Sight=>"True sight",Survey=>"Scout map"
);
options!(Wave, Sine=>"Sine", Pulse=>"Pulse", Triangle=>"Triangle", Saw=>"Saw", Noise=>"Noise");
options!(FxArea, View=>"View", Map=>"Map", Tile=>"Tile", Location=>"Location", Subject=>"Self");
options!(Driver, Constant=>"Constant", Low=>"Inverse property", Live=>"Property", Previous=>"Previous", Current=>"Current", Amount=>"Change amount");
options!(Scope,
    Player => "Player",
    Subject => "Self"
);
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub key: Key,
    pub compare: Compare,
    pub mutation: Mutation,
    pub edge: Edge,
    pub scope: Scope,
    pub name: String,
    pub item: Id,
    pub threshold: i32,
    pub replies: [String; 2],
    pub objective: String,
    pub location: Id,
    pub radius: u32,
    pub pause: [u32; 2],
    pub duration: u32,
    pub strength: u32,
    pub fade: u32,
    pub cue: Id,

    pub grade: Option<Id>,
    pub area: FxArea,
    pub driver: Driver,
    pub full: u32,
    pub sample: u32,
    pub fees: [u32; 2],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub previous: i32,
    pub current: i32,
}
impl Change {
    pub fn format(self, s: &str) -> String {
        s.replace("{previous}", &self.previous.to_string())
            .replace("{current}", &self.current.to_string())
            .replace(
                "{amount}",
                &self.current.abs_diff(self.previous).to_string(),
            )
    }
}
impl Edge {
    pub fn matches(self, c: Change, n: i32) -> bool {
        let (a, b) = (c.previous, c.current);
        match self {
            Self::Changes => a != b,
            Self::Increases => b > a,
            Self::Decreases => b < a,
            Self::Falls => a >= n && b < n,
            Self::Rises => a <= n && b > n,
            Self::Becomes => a != b && b == n,
        }
    }
}
impl Compare {
    pub fn test(self, v: i32, n: i32) -> bool {
        match self {
            Self::AtLeast => v >= n,
            Self::Above => v > n,
            Self::Below => v < n,
            Self::AtMost => v <= n,
            Self::Equal => v == n,
            Self::Different => v != n,
        }
    }
}
impl Settings {
    pub fn read(
        &self,
        rules: &Rules,
        p: &Player,
        w: &Fixtures,
        b: Binding,
        minute: u16,
        name: &str,
    ) -> Option<i32> {
        use Key::*;
        let int = |n: u32| n.min(i32::MAX as u32) as i32;
        let percent =
            |n: u32, max: u32| (u64::from(n) * 100 / u64::from(max.max(1))).min(100) as i32;
        let subject = self.scope == Scope::Subject && b.placement != Id::MAX;
        if subject && self.key == Variable {
            return Some(
                *w.variables
                    .get(&b.placement)
                    .and_then(|m| m.get(name))
                    .unwrap_or(&0),
            );
        }
        if subject && self.key == Flag {
            return Some(w.flags.get(&b.placement).is_some_and(|f| f.contains(name)) as i32);
        }
        let id = b.placement;
        if self.key == Minute {
            return Some(i32::from(minute));
        }
        let a = if subject {
            rules
                .actors
                .get(&rules.behaviors.get(&b.behavior)?.speaker?)?
        } else {
            rules.actors.get(&p.actor)?
        };
        let hp = if subject {
            w.hp.get(&id)
                .copied()
                .unwrap_or(10 + u32::from(a.attributes[0]))
        } else {
            p.hp
        };
        let stats = if subject { a.attributes } else { p.stats(a) };
        let condition = |c| {
            if subject {
                w.conditions.get(&id).is_some_and(|m| m.contains_key(&c))
            } else {
                p.conditions.contains_key(&c)
            }
        };
        Some(match self.key {
            Disposition => a.profile.alignment as i32,
            Skill if subject => *a.profile.skills.get(name).unwrap_or(&0),
            Skill => *p.skills.get(name).unwrap_or(&0),
            Health => int(hp),
            Percent => percent(
                hp,
                if subject {
                    10 + u32::from(a.attributes[0])
                } else {
                    actor::max_hp(p.xp)
                },
            ),
            Strength => stats[0].into(),
            Dexterity => stats[1].into(),
            Intelligence => stats[2].into(),
            Poison => condition(Condition::Poison) as i32,
            Sleep => condition(Condition::Sleep) as i32,
            Invisible => condition(Condition::Invisible) as i32,

            Count => if subject { &a.inventory } else { &p.inventory }
                .get(&self.item)
                .copied()
                .unwrap_or(0)
                .min(i32::MAX as usize) as i32,
            _ if subject => return None,
            Variable => *p.properties.get(name).unwrap_or(&0),
            Flag => p.flags.contains(name) as i32,
            Mana => int(p.mp),
            ManaPercent => percent(p.mp, stats[2].into()),
            Gold => int(p.gold),
            Xp => int(p.xp),
            Level => actor::level(p.xp) as i32,
            Equipped => p.equipped.contains(self.item) as i32,
            Shield => int(p.shield),
            Light => int(p.light),
            Stage => int(*p.quests.get(name).unwrap_or(&0)),
            Rain => p.weather[0].into(),
            Fog => p.weather[1].into(),
            Storm => p.weather[2].into(),
            Minute => unreachable!(),
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub fn write(
        &self,
        p: &mut Player,
        w: &mut Fixtures,
        id: Id,
        name: &str,
        old: i32,
        n: i32,
        caps: [u32; 2],
    ) -> Result<(), Error> {
        let v = match self.mutation {
            Mutation::Add => old.saturating_add(n),
            Mutation::Subtract => old.saturating_sub(n),
            Mutation::Set => n,
        };
        let positive = v.max(0) as u32;
        let flag = |set: &mut BTreeSet<String>| {
            if v == 0 {
                set.remove(name);
            } else {
                set.insert(name.into());
            }
        };
        use Key::*;
        match (
            if id == Id::MAX {
                Scope::Player
            } else {
                self.scope
            },
            self.key,
        ) {
            (Scope::Subject, Health) => {
                w.hp.insert(id, positive.min(caps[0]));
            }
            (Scope::Subject, Variable) => {
                w.variables.entry(id).or_default().insert(name.into(), v);
            }
            (Scope::Subject, Flag) => flag(w.flags.entry(id).or_default()),
            (Scope::Subject, _) => return Err(Error::Invalid),
            (_, Variable) => {
                p.properties.insert(name.into(), v);
            }
            (_, Skill) => {
                p.skills.insert(name.into(), v.clamp(0, 100));
            }
            (_, Flag) => flag(&mut p.flags),
            (_, Health) => p.hp = positive.min(actor::max_hp(p.xp)),
            (_, Mana) => p.mp = positive.min(caps[1]),
            (_, Gold) => p.gold = v.try_into().map_err(|_| Error::Gold)?,
            (_, Xp) => p.xp = positive,
            (_, Light) => p.light = positive,
            (_, Shield) => p.shield = positive,
            _ => return Err(Error::Invalid),
        }
        Ok(())
    }
}
options!(Garment,
    Travel => "Traveller", Ranger => "Ranger", Surcoat => "Surcoat",
    Gown => "Gown", Apron => "Apron", Vest => "Vest", Habit => "Habit",
);
/// Cosmetic choices are independent of starting items and live equipment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Appearance {
    pub female: bool,
    pub garment: Garment,
    pub face: u8,
    pub skin: u8,
    pub hair: u8,
    pub beard: u8,
    pub hair_color: u8,
    pub tunic: u8,
    pub leather: u8,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            female: false,
            garment: Garment::Travel,
            face: 2,
            skin: 2,
            hair: 0,
            beard: 1,
            hair_color: 2,
            tunic: 2,
            leather: 1,
        }
    }
}
impl Appearance {
    pub const MAX_PRESETS: usize = 128;
    pub const MAX_NAME: usize = 32;
    pub fn valid(self) -> bool {
        self.face < 6
            && self.hair < 10
            && self.beard < 5
            && [self.skin, self.hair_color, self.tunic, self.leather]
                .into_iter()
                .all(|c| c < 7)
    }
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default)]
    pub loadout: Option<Loadout>,
    #[serde(default)]
    pub humanoid: bool,
    pub undead: bool,
    #[serde(default)]
    pub skills: BTreeMap<String, i32>,
    pub alignment: Alignment,
    pub group: u8,
    pub loot: Id,
    pub amount: [u32; 2],
    pub gold: u32,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goods {
    pub gear: Option<Gear>,
    pub station: Station,
    pub yield_count: u32,
    pub reach: u32,
    pub lit: Id,
    pub spent: Id,
    pub recipe: BTreeMap<Id, usize>,
    pub harvest: u32,
    pub days: u32,
    pub reagent: bool,
    pub local: bool,
    pub still: BTreeSet<String>,
    pub order: u32,
    pub appearances: BTreeMap<String, Id>,
    pub animated: bool,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub map: Id,
    pub level: i16,
    pub point: [i32; 2],
    pub radius: u32,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sound {
    #[serde(default)]
    pub wave: Wave,
    #[serde(default)]
    pub end_hz: u32,
    pub name: String,
    pub hz: u32,
    pub ms: u32,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalogs {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<(String, Appearance)>,
    #[serde(default)]
    pub weather: BTreeMap<Id, [u8; 3]>,
    #[serde(default)]
    pub icons: BTreeMap<Id, Vec<u8>>,
    #[serde(default)]
    pub summon: BTreeMap<Id, Id>,
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    #[serde(default)]
    pub books: BTreeMap<Id, String>,
    pub flags: BTreeMap<String, String>,
    pub locations: BTreeMap<Id, Place>,
    pub sounds: BTreeMap<Id, Sound>,
}
impl Player {
    pub fn stats(&self, a: &Actor) -> [u8; 3] {
        std::array::from_fn(|i| a.attributes[i].saturating_add(self.bonus[i]))
    }
    pub fn points(&self) -> u32 {
        (actor::level(self.xp) - 1).saturating_sub(self.bonus.iter().map(|&n| u32::from(n)).sum())
    }
    pub fn craft(&mut self, r: &Rules, item: Id) -> Result<(), Error> {
        self.craft_at(r, item, Station::Hand)
    }
    pub fn craft_at(&mut self, r: &Rules, item: Id, station: Station) -> Result<(), Error> {
        self.craft_here(r, item, station, 0)
    }
    pub fn craft_here(
        &mut self,
        r: &Rules,
        item: Id,
        station: Station,
        local: Id,
    ) -> Result<(), Error> {
        let goods = &r.items.get(&item).ok_or(Error::Invalid)?.goods;
        if goods.local && local != item {
            return Err(Error::Target);
        }
        if goods.station != Station::Hand && goods.station != station {
            return Err(Error::Target);
        }
        let recipe = &goods.recipe;
        if recipe.is_empty() {
            return Err(Error::Invalid);
        }
        let mut next = self.clone();
        for (&i, &n) in recipe {
            if next.equipped.contains(i) && next.inventory.get(&i).copied().unwrap_or_default() <= n
            {
                return Err(Error::MissingItem(i));
            }
            next.remove(i, n)?;
        }
        inventory::give(&mut next.inventory, item, goods.yield_count.max(1) as usize)
            .map_err(|_| Error::Overflow)?;
        *self = next;
        Ok(())
    }
}
impl Rules {
    pub fn rename_flag(&mut self, old: &str, new: &str) -> bool {
        self.rename_symbol(false, old, new)
    }
    pub fn flag_names(&self) -> BTreeSet<String> {
        self.symbols(false)
    }
    pub fn registry(&self, var: bool) -> &BTreeMap<String, String> {
        if var {
            &self.catalogs.variables
        } else {
            &self.catalogs.flags
        }
    }
    pub fn registry_mut(&mut self, var: bool) -> &mut BTreeMap<String, String> {
        if var {
            &mut self.catalogs.variables
        } else {
            &mut self.catalogs.flags
        }
    }
    pub fn symbols(&self, var: bool) -> BTreeSet<String> {
        let mut names = self.registry(var).keys().cloned().collect::<BTreeSet<_>>();
        for g in self.behaviors.values().flat_map(|b| b.events.values()) {
            for (&id, step) in &g.nodes {
                if let Step::Op(op) = step
                    && g.references_symbol(id, op.kind, var)
                {
                    names.insert(op.key.clone());
                }
            }
            for s in g.settings.values().filter(|s| {
                s.key == if var { Key::Variable } else { Key::Flag } && !s.name.is_empty()
            }) {
                names.insert(s.name.clone());
            }
        }
        names.remove("");
        names
    }
    pub fn rename_symbol(&mut self, var: bool, old: &str, new: &str) -> bool {
        let names = self.symbols(var);
        if new.trim().is_empty() || !names.contains(old) || names.contains(new) {
            return false;
        }
        let table = self.registry_mut(var);
        let desc = table.remove(old).unwrap_or_default();
        table.insert(new.into(), desc);
        for g in self
            .behaviors
            .values_mut()
            .flat_map(|b| b.events.values_mut())
        {
            let ids = g
                .nodes
                .iter()
                .filter_map(|(&id, step)| match step {
                    Step::Op(op) if op.key == old && g.references_symbol(id, op.kind, var) => {
                        Some(id)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            for id in ids {
                if let Some(Step::Op(op)) = g.nodes.get_mut(&id) {
                    op.key = new.into();
                }
            }
            for s in g.settings.values_mut() {
                if s.key == (if var { Key::Variable } else { Key::Flag }) && s.name == old {
                    s.name = new.into();
                }
            }
        }
        true
    }
}
impl EventGraph {
    pub fn references_symbol(&self, id: Id, kind: Kind, var: bool) -> bool {
        (!var && matches!(kind, Kind::Flag | Kind::Set | Kind::Clear))
            || (matches!(kind, Kind::Property | Kind::Modify)
                && self.settings.get(&id).map_or(Key::Variable, |s| s.key)
                    == if var { Key::Variable } else { Key::Flag })
    }
}

impl Settings {
    pub fn supported(&self, write: bool) -> bool {
        use Key::*;
        if self.scope == Scope::Subject {
            matches!(self.key, Variable | Health | Flag)
                || (!write
                    && matches!(
                        self.key,
                        Percent
                            | Skill
                            | Disposition
                            | Minute
                            | Strength
                            | Dexterity
                            | Intelligence
                            | Poison
                            | Sleep
                            | Invisible
                            | Count
                    ))
        } else {
            !write
                || matches!(
                    self.key,
                    Variable | Health | Mana | Gold | Xp | Flag | Shield | Light | Skill
                )
        }
    }
}
