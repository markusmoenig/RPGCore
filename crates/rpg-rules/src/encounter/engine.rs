use super::*;
#[derive(Clone, Debug, Default)]
pub struct Context {
    pub minute: u16,
    pub seed: u32,
    /// Answers are replayed against the original snapshot. No pending
    /// request has committed a reward, cost, or external effect.
    pub answers: Vec<bool>,
    pub purchase: Option<Id>,
    pub used: Option<Id>,
    pub door: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Open,
    Travel(Id),
    Walk([i32; 2]),
    Quake,
    Sound(u8),
    Recall,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub message: String,
    pub question: Option<String>,
    pub stock: Vec<Id>,
    pub effects: Vec<Effect>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Full,
    UnknownSpell,
    MissingItem(Id),
    Cost(spell::CastError),
    Overflow,
    Gold,
    Target,
    Quest,
    Declined,
}
struct Run<'a> {
    rules: &'a Rules,
    event: &'a Behavior,
    binding: Binding,
    trigger: Trigger,
    ctx: &'a Context,
    player: Player,
    world: Fixtures,
    report: Report,
    answers: usize,
    claim: bool,
    seed: u32,
}
impl Rules {
    pub fn interact(
        &self,
        b: Binding,
        world: &mut Fixtures,
        player: &mut Player,
    ) -> Result<Outcome, Error> {
        if world.unlocked.contains(&b.placement) {
            return Ok(Outcome::Unlock);
        }
        if world.claimed.contains(&b.placement) {
            return Ok(Outcome::Empty);
        }
        let r = self.execute(b, Trigger::Interact, &Context::default(), world, player)?;
        if r.question.is_some() {
            return Err(Error::Invalid);
        }
        if world.unlocked.contains(&b.placement) {
            Ok(Outcome::Unlock)
        } else {
            Ok(Outcome::Message(r.message))
        }
    }

    pub fn execute(
        &self,
        b: Binding,
        trigger: Trigger,
        ctx: &Context,
        world: &mut Fixtures,
        player: &mut Player,
    ) -> Result<Report, Error> {
        let event = self.behaviors.get(&b.behavior).ok_or(Error::Invalid)?;
        let graph = event.events.get(&trigger).ok_or(Error::Invalid)?;
        if b.placement == 0 || graph.nodes.contains_key(&0) {
            return Err(Error::Invalid);
        }
        let mut run = Run {
            rules: self,
            event,
            binding: b,
            trigger,
            ctx,
            world: world.clone(),
            player: player.clone(),
            report: Report::default(),
            answers: 0,
            claim: false,
            seed: ctx.seed,
        };
        let mut error = Error::Invalid;
        let path = behavior::run_path(
            0,
            |node, output| behavior::wire(&graph.wires, OutputPort { node, output }).map(|w| w.to),
            |node| match run.step(node, graph.nodes.get(&node)?) {
                Ok(output) if run.report.question.is_none() => Some(output),
                Ok(_) => None,
                Err(e) => {
                    error = e;
                    None
                }
            },
        );
        if let Some(question) = run.report.question {
            return Ok(Report {
                question: Some(question),
                ..Report::default()
            });
        }
        path.map_err(|_| error)?;
        if !run.report.stock.is_empty() {
            let Some(item) = ctx.purchase else {
                let stock = run.report.stock;
                let question = if stock.len() == 1 {
                    let i = &self.items[&stock[0]];
                    format!("Buy {} for {} gold?", i.name, i.price)
                } else {
                    "Choose an item".into()
                };
                return Ok(Report {
                    question: Some(question),
                    stock,
                    ..Report::default()
                });
            };
            if !run.report.stock.contains(&item) {
                return Err(Error::Invalid);
            }
            let i = &self.items[&item];
            run.player.gold = run.player.gold.checked_sub(i.price).ok_or(Error::Gold)?;
            inventory::give(&mut run.player.inventory, item, 1).map_err(|_| Error::Overflow)?;
            run.report.message = format!("Bought {i}");
            run.report.stock.clear();
        } else if ctx.purchase.is_some() {
            return Err(Error::Invalid);
        }
        if run.claim && !run.world.claimed.insert(b.placement) {
            return Ok(Report {
                message: "Already empty".into(),
                ..Report::default()
            });
        }
        *player = run.player;
        *world = run.world;
        Ok(run.report)
    }

    pub fn use_item(&self, id: Id, p: &mut Player) -> Result<String, Error> {
        let item = self.items.get(&id).ok_or(Error::Invalid)?;
        if p.hp == 0 || p.inventory.get(&id).copied().unwrap_or(0) == 0 {
            return Err(Error::MissingItem(id));
        }
        use ItemKind::*;
        let action = match item.kind {
            Weapon | Ranged | Armor => {
                let slot = if item.kind == Armor {
                    &mut p.armor
                } else {
                    &mut p.weapon
                };
                *slot = (*slot != Some(id)).then_some(id);
                if slot.is_some() {
                    "Equipped"
                } else {
                    "Removed"
                }
            }
            Key | Misc => return Err(Error::Target),
            kind => {
                match kind {
                    Torch => p.light = p.light.saturating_add(item.power),
                    Mana => {
                        if actor::heal(
                            &mut p.mp,
                            self.actors.get(&p.actor).ok_or(Error::Invalid)?.attributes[2].into(),
                            item.power,
                        ) == 0
                        {
                            return Err(Error::Full);
                        }
                    }
                    _ => {
                        if actor::heal(&mut p.hp, actor::max_hp(p.xp), item.power) == 0 {
                            return Err(Error::Full);
                        }
                    }
                }
                p.remove(id, 1)?;
                "Used"
            }
        };
        Ok(format!("{action} {}", item.name))
    }

    pub fn strike(
        &self,
        b: Binding,
        world: &mut Fixtures,
        p: &mut Player,
        magic: Option<u32>,
        roll: u32,
    ) -> Result<String, Error> {
        let npc = self
            .behaviors
            .get(&b.behavior)
            .and_then(|e| e.speaker)
            .and_then(|a| self.actors.get(&a))
            .ok_or(Error::Target)?;
        let [strength, dex, _] = self.actors.get(&p.actor).ok_or(Error::Invalid)?.attributes;
        let weapon = p.weapon.and_then(|id| self.items.get(&id));
        let hp = world
            .hp
            .get(&b.placement)
            .copied()
            .unwrap_or(10 + u32::from(npc.attributes[0]));
        if p.hp == 0 || hp == 0 {
            return Err(Error::Target);
        }
        let armor = npc
            .inventory
            .keys()
            .filter_map(|i| self.items.get(i))
            .filter(|i| i.kind == ItemKind::Armor)
            .map(|i| i.power)
            .max()
            .unwrap_or(0);
        let Some(hit) = magic.or_else(|| {
            actor::physical_damage(
                strength,
                dex,
                npc.attributes[1],
                weapon.is_none_or(|i| i.kind != ItemKind::Ranged),
                weapon.map_or(2, |i| i.power),
                armor,
                roll,
            )
        }) else {
            return Ok("Missed".into());
        };
        let left = hp.saturating_sub(hit);
        world.hp.insert(b.placement, left);
        world.reactions.insert(b.placement, Reaction::Hostile);
        if left == 0 {
            p.xp = p.xp.saturating_add(npc.reward);
            world.hidden.insert(b.placement);
            Ok(format!("Defeated {}  +{} XP", npc.name, npc.reward))
        } else {
            Ok(format!("{}  −{hit} HP   ·   {left} left", npc.name))
        }
    }
    pub fn cast(
        &self,
        id: Id,
        p: &mut Player,
        world: &mut Fixtures,
        target: Option<Binding>,
        door: bool,
    ) -> Result<Report, Error> {
        let caster = self.actors.get(&p.actor).ok_or(Error::Invalid)?;
        if !p.spells.contains(&id) {
            return Err(Error::UnknownSpell);
        }
        let s = self.spells.get(&id).ok_or(Error::Invalid)?;
        if p.hp == 0 || s.power == 0 {
            return Err(Error::Invalid);
        }
        let payment = spell::payment(
            actor::level(p.xp),
            p.mp,
            s.level,
            s.mana,
            &s.reagents,
            &p.inventory,
            |i| i,
        )
        .map_err(Error::Cost)?;
        let mut r = Report::default();
        let n = s.power;
        let result = match s.effect {
            Magic::Heal => {
                let amount = actor::heal(&mut p.hp, actor::max_hp(p.xp), n);
                if amount == 0 {
                    return Err(Error::Full);
                }
                format!("restored {amount} HP")
            }
            Magic::Mana => {
                let amount = actor::heal(&mut p.mp, caster.attributes[2].into(), n);
                if amount == 0 {
                    return Err(Error::Full);
                }
                format!("restored {amount} MP")
            }
            Magic::Shield => {
                p.shield = p.shield.saturating_add(n);
                format!("+{n} shield")
            }
            Magic::Light => {
                p.light = p.light.saturating_add(n);
                format!("{n} steps of light")
            }
            Magic::Unlock => {
                if !door {
                    return Err(Error::Target);
                }
                if let Some(b) = target {
                    world.unlocked.insert(b.placement);
                }
                r.effects.push(Effect::Open);
                "opened the door".into()
            }
            Magic::Recall => {
                r.effects.push(Effect::Recall);
                "returning to the entrance".into()
            }
            Magic::Strike => self.strike(target.ok_or(Error::Target)?, world, p, Some(n), 0)?,
        };
        for (item, n) in payment {
            p.remove(item, n)?;
        }
        p.mp -= s.mana;
        r.message = format!("{} {result}", s.name);
        Ok(r)
    }
}

impl Run<'_> {
    fn ask(&mut self, text: String) -> bool {
        let Some(&answer) = self.ctx.answers.get(self.answers) else {
            self.report.question = Some(text);
            return false;
        };
        self.answers += 1;
        answer
    }
    fn step(&mut self, node: Id, step: &Step) -> Result<Output, Error> {
        let p = &mut self.player;
        let r = &mut self.report;
        match step {
            Step::Op(op) => return self.operation(node, op),
            Step::HasItem { item } => return Ok(Output::branch(p.inventory.contains_key(item))),
            Step::GiveItem { item, count } => {
                if *count == 0 {
                    return Err(Error::Invalid);
                }
                let name = self.rules.items.get(item).ok_or(Error::Invalid)?;
                inventory::give(&mut p.inventory, *item, *count as usize)
                    .map_err(|_| Error::Overflow)?;
                self.claim = true;
                r.message = format!("Received {name} × {count}");
            }
            Step::TakeItem { item } => {
                let name = self.rules.items.get(item).ok_or(Error::Invalid)?;
                p.remove(*item, 1)?;
                r.message = format!("Used {name}");
            }
            Step::Cast { spell } => {
                let b = self.binding;
                let cast = self
                    .rules
                    .cast(*spell, p, &mut self.world, Some(b), self.ctx.door)?;
                r.message = cast.message;
                r.effects.extend(cast.effects);
            }
            Step::DrainHealth { amount } => {
                let damage = (*amount).min(p.hp.saturating_sub(1));
                p.hp -= damage;
                r.message = format!("Lost {damage} HP");
            }
            Step::Say(text) => {
                r.message = if let Some(actor) = self.event.speaker {
                    format!(
                        "{} — {text}",
                        self.rules.actors.get(&actor).ok_or(Error::Invalid)?.name
                    )
                } else {
                    text.clone()
                }
            }
            Step::Unlock => {
                self.world.unlocked.insert(self.binding.placement);
                r.effects.push(Effect::Open);
                r.message = "Unlocked".into();
            }
        }
        Ok(Output::Next)
    }
    fn operation(&mut self, node: Id, op: &Operation) -> Result<Output, Error> {
        use Kind::*;
        if !op.valid(self.rules) {
            return Err(Error::Invalid);
        }
        let k = &op.key;
        let n = op.value as u32;
        let id = self.binding.placement;
        let hour = i32::from(self.ctx.minute / 60);
        let test = Output::branch;
        let p = &mut self.player;
        let w = &mut self.world;
        let r = &mut self.report;
        match op.kind {
            Always => return Ok(Output::Yes),
            Choice => return Ok(test(self.ask(k.clone()))),
            Active => return Ok(test(p.quests.contains_key(k))),
            Complete => return Ok(test(p.completed.contains(k))),
            Used => return Ok(test(self.ctx.used == Some(n))),
            Missing => return Ok(test(!p.inventory.contains_key(&n))),
            Flag => return Ok(test(p.flags.contains(k))),
            Attribute => {
                return Ok(test(
                    i32::from(
                        self.rules
                            .actors
                            .get(&p.actor)
                            .ok_or(Error::Invalid)?
                            .attributes[op.extra as usize],
                    ) >= op.value,
                ));
            }
            Property => return Ok(test(p.properties.get(k).copied().unwrap_or(0) >= op.value)),
            Chance => {
                self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                return Ok(test((self.seed >> 8) % 100 < n));
            }
            Hours => {
                return Ok(test(if op.value < op.extra {
                    (op.value..op.extra).contains(&hour)
                } else {
                    hour >= op.value || hour < op.extra
                }));
            }
            Time => {
                return Ok(test(
                    n == match hour {
                        6..=17 => 0,
                        18..=20 => 1,
                        _ => 2,
                    },
                ));
            }
            Reaction => {
                let base = self
                    .event
                    .speaker
                    .and_then(|a| self.rules.actors.get(&a))
                    .map_or(super::Reaction::Neutral, |a| a.reaction);
                return Ok(test(
                    w.reactions.get(&id).copied().unwrap_or(base)
                        == super::Reaction::ALL[n as usize],
                ));
            }
            SetReaction => {
                w.reactions.insert(id, super::Reaction::ALL[n as usize]);
            }
            Guard | Stay | Wander => {
                w.routines.insert(
                    id,
                    match op.kind {
                        Guard => Routine::Guard,
                        Wander => Routine::Wander,
                        _ => Routine::Stationary,
                    },
                );
            }
            Set => {
                p.flags.insert(k.clone());
            }
            Clear => {
                p.flags.remove(k);
            }
            Start => {
                p.completed.remove(k);
                p.quests.entry(k.clone()).or_insert(1);
                r.message = format!("Quest started · {k}");
            }
            Update => {
                *p.quests.get_mut(k).ok_or(Error::Quest)? = n;
                r.message = format!("{k} · Stage {n}");
            }
            Finish => {
                p.quests.remove(k).ok_or(Error::Quest)?;
                p.completed.insert(k.clone());
                r.message = format!("Completed · {k}");
            }
            Modify => {
                let v = p.properties.entry(k.clone()).or_default();
                *v = v.saturating_add(op.value);
            }
            Xp | Gold => {
                if !p.milestones.insert((id, self.trigger, node)) {
                    return Ok(Output::Next);
                }
                let (balance, label) = if op.kind == Xp {
                    (&mut p.xp, "XP")
                } else {
                    (&mut p.gold, "gold")
                };
                *balance = balance.checked_add(n).ok_or(Error::Overflow)?;
                r.message = format!("+{n} {label}");
            }
            Shop => {
                if !r.stock.contains(&n) {
                    r.stock.push(n);
                }
            }
            Healer => {
                if self.ask(format!("Restore health and mana for {n} gold?")) {
                    let p = &mut self.player;
                    p.gold = p.gold.checked_sub(n).ok_or(Error::Gold)?;
                    p.hp = actor::max_hp(p.xp);
                    p.mp = self
                        .rules
                        .actors
                        .get(&p.actor)
                        .ok_or(Error::Invalid)?
                        .attributes[2]
                        .into();
                    self.report.message = "Health and mana restored".into();
                } else if self.report.question.is_none() {
                    return Err(Error::Declined);
                }
            }
            Teach => {
                p.spells.insert(n);
                r.message = format!("Learned {}", self.rules.spells[&n].name);
            }
            Damage => {
                p.damage(n);
                r.message = format!("Hit for {n}");
            }
            Hide => {
                w.hidden.insert(id);
            }
            Blocking => {
                w.blocking.insert(id, n != 0);
            }
            Open => r.effects.push(Effect::Open),
            Travel => r.effects.push(Effect::Travel(n)),
            Walk => r.effects.push(Effect::Walk([op.value, op.extra])),
            Quake => r.effects.push(Effect::Quake),
            Sound => r.effects.push(Effect::Sound(n as u8)),
            Tint => p.tint = Some(n as u8),
            Reset => p.tint = None,
            Win => {
                p.won = true;
                r.message = "Adventure complete".into();
            }
        }
        Ok(Output::Next)
    }
}
