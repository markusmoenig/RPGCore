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
