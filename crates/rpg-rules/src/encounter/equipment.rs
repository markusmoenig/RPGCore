//! Keep the currently used unit at the end of the stack. Unused units need no record.
use super::*;
impl Player {
    pub fn light_item(&mut self, id: Id, item: &Item) -> Result<String, Error> {
        if !self.inventory.contains_key(&id) {
            return Err(Error::MissingItem(id));
        }
        if self.torch == Some(id) {
            self.snuff();
            return Ok("Extinguished".into());
        }
        if item.power == 0 {
            return Err(Error::Invalid);
        }
        self.snuff();
        let fuel = self
            .fuel
            .get_mut(&id)
            .and_then(Vec::pop)
            .unwrap_or(item.power);
        self.torch = Some(id);
        self.light = self.light.saturating_add(fuel);
        self.burning = fuel;
        Ok(format!("Lit {} · {fuel} steps", item.name))
    }
    pub fn snuff(&mut self) {
        if let Some(id) = self.torch.take() {
            self.light = self.light.saturating_sub(self.burning);
            if self.burning > 0 {
                self.fuel.entry(id).or_default().push(self.burning);
            }
            self.burning = 0;
        }
    }
    pub fn tick_items(&mut self) {
        if let Some(id) = self.torch {
            self.burning = self.burning.saturating_sub(1);
            if self.burning == 0 {
                self.torch = None;
                let _ = self.remove(id, 1);
            }
        }
        self.light = self.light.saturating_sub(1);
    }
    pub fn drop_item(&mut self, id: Id) -> Result<(u32, bool), Error> {
        if !self.inventory.contains_key(&id) {
            return Err(Error::MissingItem(id));
        }
        let lit = self.torch == Some(id);
        if lit {
            self.snuff();
        }
        let fuel = self
            .fuel
            .get_mut(&id)
            .and_then(Vec::pop)
            .unwrap_or_default();
        self.remove(id, 1)?;
        Ok((fuel, lit))
    }
    pub fn recover(&mut self, id: Id, item: &Item, fuel: u32, lit: bool) -> Result<(), Error> {
        inventory::give(&mut self.inventory, id, 1).map_err(|_| Error::Overflow)?;
        if fuel > 0 {
            self.fuel.entry(id).or_default().push(fuel);
        }
        if lit && self.torch.is_none() {
            self.light_item(id, item)?;
        }
        Ok(())
    }
}

impl ItemKind {
    pub fn models(self) -> &'static [Gear] {
        use Gear::*;
        match self {
            Self::Weapon => &[Sword, Knife, Axe, Hammer, Flail, Staff],
            Self::Ranged => &[Bow, Knife, Stone, Bomb],
            Self::Armor => &[
                Leather, Mail, Plate, Robe, Tunic, Shield, Buckler, Hood, Helm,
            ],
            _ => &[],
        }
    }
}
impl Item {
    pub fn gear(&self) -> Option<Gear> {
        self.goods
            .gear
            .or_else(|| self.kind.models().first().copied())
    }
}
impl Gear {
    pub fn slot(self) -> Slot {
        match self {
            Self::Shield | Self::Buckler => Slot::Off,
            Self::Hood | Self::Helm => Slot::Head,
            Self::Leather | Self::Mail | Self::Plate | Self::Robe | Self::Tunic => Slot::Body,
            _ => Slot::Main,
        }
    }
}

/// An equipped unit stays in its owner's inventory until removed.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Loadout {
    pub weapon: Option<Id>,
    pub armor: Option<Id>,
    pub off_hand: Option<Id>,
    pub head: Option<Id>,
}
impl Loadout {
    pub fn slot_mut(&mut self, s: Slot) -> &mut Option<Id> {
        match s {
            Slot::Main => &mut self.weapon,
            Slot::Off => &mut self.off_hand,
            Slot::Body => &mut self.armor,
            Slot::Head => &mut self.head,
        }
    }
    pub fn get(mut self, s: Slot) -> Option<Id> {
        *self.slot_mut(s)
    }
    pub fn clear(&mut self, id: Id) {
        for &slot in Slot::ALL {
            if self.get(slot) == Some(id) {
                *self.slot_mut(slot) = None;
            }
        }
    }
    pub fn contains(self, id: Id) -> bool {
        Slot::ALL.iter().any(|&s| self.get(s) == Some(id))
    }
    pub fn valid(self, r: &Rules, bag: &BTreeMap<Id, usize>) -> bool {
        Slot::ALL.iter().all(|&s| {
            self.get(s).is_none_or(|id| {
                bag.get(&id).is_some_and(|n| *n > 0)
                    && r.items
                        .get(&id)
                        .and_then(Item::gear)
                        .is_some_and(|g| g.slot() == s)
            })
        })
    }
    pub fn protection(self, r: &Rules) -> u32 {
        [self.armor, self.off_hand, self.head]
            .into_iter()
            .flatten()
            .filter_map(|i| r.items.get(&i))
            .fold(0u32, |n, i| n.saturating_add(i.power))
    }
}
impl Actor {
    /// Without an explicit starting loadout, NPCs take the strongest owned item for each slot.
    pub fn loadout(&self, r: &Rules) -> Loadout {
        self.profile.loadout.unwrap_or_else(|| {
            let mut equipment = Loadout::default();
            for &id in self.inventory.keys() {
                let Some(item) = r.items.get(&id) else {
                    continue;
                };
                let Some(model) = item.gear() else { continue };
                let slot = equipment.slot_mut(model.slot());
                if slot.is_none_or(|old| r.items[&old].power < item.power) {
                    *slot = Some(id);
                }
            }
            equipment
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armor_and_shields_have_separate_slots_and_leave_the_bag_cleanly() {
        let mut r = Rules {
            catalogs: Default::default(),
            player: 1,
            items: Default::default(),
            actors: Default::default(),
            spells: Default::default(),
            behaviors: Default::default(),
        };
        let mut p = Player {
            hp: 20,
            ..Default::default()
        };
        for (id, model) in [
            (1, Gear::Plate),
            (2, Gear::Shield),
            (3, Gear::Helm),
            (4, Gear::Buckler),
        ] {
            r.items.insert(
                id,
                Item {
                    name: model.label().into(),
                    kind: ItemKind::Armor,
                    icon: id,
                    price: 0,
                    power: id,
                    goods: Goods {
                        gear: Some(model),
                        ..Default::default()
                    },
                },
            );
            p.inventory.insert(id, 1);
            r.use_item(id, &mut p).unwrap();
        }
        assert_eq!(p.equipped.off_hand, Some(4));
        assert_eq!(p.equipped.protection(&r), 8);
        assert!(!p.equipped.contains(2));
        assert!(p.equipped.valid(&r, &p.inventory));
        p.drop_item(4).unwrap();
        assert_eq!(p.equipped.off_hand, None);
        assert_eq!(p.equipped.protection(&r), 4);
        p.equipped.off_hand = Some(1);
        assert!(!p.equipped.valid(&r, &p.inventory));
    }
}
