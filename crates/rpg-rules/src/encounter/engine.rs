use super::*;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Context {
    pub change: Option<Change>,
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
    Magic(Id),
    CastMenu,
    Move(Kind, Settings),
    Destination(Id),
    Tone(Id),
    Visual(Settings, u8),
    ClearVisual(Settings),
    Shake(Settings),

    Open,
    Travel(Id),
    Walk([i32; 2]),
    Quake,
    Sound(u8),
    Recall,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub replies: Option<[String; 2]>,
    pub lines: Vec<String>,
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
        self.execute_with_cast(b, trigger, ctx, world, player, |id, p, w| {
            self.cast(id, p, w, Some(b), ctx.door)
        })
    }

    /// Resolve a Cast card against the host's editable spell graph. The hook
    /// receives the draft at that exact point in the path. Like the returned
    /// effects, defer external changes until the event commits without a prompt.
    pub fn execute_with_cast(
        &self,
        b: Binding,
        trigger: Trigger,
        ctx: &Context,
        world: &mut Fixtures,
        player: &mut Player,
        mut cast: impl FnMut(Id, &mut Player, &mut Fixtures) -> Result<Report, Error>,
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
            |node| {
                let result = match graph.nodes.get(&node)? {
                    Step::Cast { spell } => {
                        cast(*spell, &mut run.player, &mut run.world).map(|result| {
                            run.report.message = result.message;
                            run.report.lines.extend(result.lines);
                            run.report.effects.extend(result.effects);
                            Output::Next
                        })
                    }
                    step => run.step(node, step),
                };
                match result {
                    Ok(output) if run.report.question.is_none() => Some(output),
                    Ok(_) => None,
                    Err(e) => {
                        error = e;
                        None
                    }
                }
            },
        );
        if let Some(question) = run.report.question {
            return Ok(Report {
                question: Some(question),
                replies: run.report.replies,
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
                let slot = p
                    .equipped
                    .slot_mut(item.gear().ok_or(Error::Invalid)?.slot());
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
                    Torch => return p.light_item(id, item),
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
        let [strength, dex, _] = p.stats(self.actors.get(&p.actor).ok_or(Error::Invalid)?);
        let weapon = p.equipped.weapon.and_then(|id| self.items.get(&id));
        let hp = world
            .hp
            .get(&b.placement)
            .copied()
            .unwrap_or(10 + u32::from(npc.attributes[0]));
        if p.hp == 0 || hp == 0 {
            return Err(Error::Target);
        }
        let armor = npc.loadout(self).protection(self);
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
            if world.conjured.remove(&b.placement) {
                world.hidden.insert(b.placement);
                return Ok("Summon dispersed".into());
            }
            p.xp = p.xp.saturating_add(npc.reward);
            for ally in p.companions.values_mut().filter(|c| c.hp > 0) {
                ally.xp = ally.xp.saturating_add(npc.reward);
            }
            world.hidden.insert(b.placement);
            if let Some(group) = world.groups.get(&b.placement)
                && world
                    .groups
                    .iter()
                    .any(|(id, g)| g == group && !world.hidden.contains(id))
            {
                return Ok(format!("Defeated {}  +{} XP", npc.name, npc.reward));
            }
            let profile = &npc.profile;
            p.gold = p.gold.saturating_add(profile.gold);
            if profile.loot != 0 {
                let lo = profile.amount[0];
                let hi = profile.amount[1].max(lo);
                let count = lo + roll % (hi - lo).saturating_add(1);
                if count != 0 {
                    let n = p.inventory.entry(profile.loot).or_default();
                    *n = n.saturating_add(count as usize);
                }
            }
            Ok(format!("Defeated {}  +{} XP", npc.name, npc.reward))
        } else {
            Ok(format!("{}  −{hit} HP   ·   {left} left", npc.name))
        }
    }
    /// Member IDs of zero refer to the leader. Reagents and rewards belong to the shared pack.
    #[allow(clippy::too_many_arguments)] // Preserve the existing party casting API.
    pub fn cast_as(
        &self,
        id: Id,
        caster: Id,
        recipient: Id,
        p: &mut Player,
        world: &mut Fixtures,
        target: Option<Binding>,
        door: bool,
    ) -> Result<Report, Error> {
        let spell = self.spells.get(&id).ok_or(Error::Invalid)?;
        let aid = matches!(spell.effect, Magic::Heal | Magic::Mana | Magic::Revive);
        if caster == 0 && (!aid || recipient == 0) {
            return self.cast(id, p, world, target, door);
        }
        let mut draft = p.clone();
        if caster != 0 {
            let member = p
                .companions
                .get(&caster)
                .filter(|a| a.hp > 0)
                .ok_or(Error::Target)?;
            if !member.spells.contains(&id) {
                return Err(Error::UnknownSpell);
            }
            draft.spells.insert(id);
            draft.mp = member.mp;
            draft.xp = member.xp;
        }
        if aid {
            let (hp, mp, xp, actor) = if recipient == 0 {
                (p.hp, p.mp, p.xp, p.actor)
            } else {
                let m = p.companions.get(&recipient).ok_or(Error::Target)?;
                (m.hp, m.mp, m.xp, recipient)
            };
            if (hp == 0) != (spell.effect == Magic::Revive) {
                return Err(Error::Target);
            }
            if caster == 0 && !p.spells.contains(&id) {
                return Err(Error::UnknownSpell);
            }
            let costs = spell::payment(
                actor::level(draft.xp),
                draft.mp,
                spell.level,
                spell.mana,
                &spell.reagents,
                &draft.inventory,
                |i| i,
            )
            .map_err(Error::Cost)?;
            let (new_hp, new_mp) = if spell.effect == Magic::Mana {
                (
                    hp,
                    mp.saturating_add(spell.power)
                        .min(if recipient == 0 {
                            p.stats(&self.actors[&actor])[2]
                        } else {
                            self.actors[&actor].attributes[2]
                        } as u32)
                        .max(mp),
                )
            } else {
                (hp.saturating_add(spell.power).min(actor::max_hp(xp)), mp)
            };
            if (hp, mp) == (new_hp, new_mp) {
                return Err(Error::Full);
            }
            let mut next = p.clone();
            for (i, n) in costs {
                next.remove(i, n)?;
            }
            if recipient == 0 {
                next.hp = new_hp;
                next.mp = new_mp;
                if hp == 0 {
                    next.conditions.clear()
                }
            } else {
                let m = next.companions.get_mut(&recipient).unwrap();
                m.hp = new_hp;
                m.mp = new_mp;
            }
            if caster == 0 {
                next.mp -= spell.mana
            } else {
                next.companions.get_mut(&caster).unwrap().mp -= spell.mana
            }
            *p = next;
            return Ok(Report {
                message: format!("{} · {}", spell.name, self.actors[&actor].name),
                ..Default::default()
            });
        }
        let xp = draft.xp;
        let report = self.cast(id, &mut draft, world, target, door)?;
        draft.companions.get_mut(&caster).unwrap().mp = draft.mp;
        draft.xp = p.xp.saturating_add(draft.xp.saturating_sub(xp));
        draft.spells.clone_from(&p.spells);
        draft.mp = p.mp;
        *p = draft;
        Ok(report)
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
        if (p.hp == 0 && s.effect != Magic::Revive) || s.power == 0 {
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
        let duration = if s.duration == 0 { n } else { s.duration };
        let cap = p.stats(caster)[2];
        let result = match s.effect {
            Magic::Heal => {
                let amount = actor::heal(&mut p.hp, actor::max_hp(p.xp), n);
                if amount == 0 {
                    return Err(Error::Full);
                }
                format!("restored {amount} HP")
            }
            Magic::Mana => {
                let amount = actor::heal(&mut p.mp, cap.into(), n);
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
            Magic::Strike | Magic::Drain => {
                let b = target.ok_or(Error::Target)?;
                let msg = self.strike(b, world, p, Some(n), 0)?;
                if s.effect == Magic::Drain {
                    actor::heal(&mut p.hp, actor::max_hp(p.xp), n);
                }
                if s.radius > 0 {
                    r.effects.push(Effect::Magic(id));
                }
                msg
            }
            Magic::Revive => {
                if p.hp != 0 {
                    return Err(Error::Target);
                }
                p.hp = n.min(actor::max_hp(p.xp));
                p.conditions.clear();
                "Revived".into()
            }
            Magic::Cure | Magic::Awaken => {
                let condition = if s.effect == Magic::Cure {
                    Condition::Poison
                } else {
                    Condition::Sleep
                };
                if p.conditions.remove(&condition).is_none() {
                    return Err(Error::Target);
                }
                "Restored".into()
            }
            Magic::Haste | Magic::Invisible | Magic::TimeStop => {
                let condition = match s.effect {
                    Magic::Haste => Condition::Haste,
                    Magic::Invisible => Condition::Invisible,
                    _ => Condition::Frozen,
                };
                p.conditions.insert(condition, duration);
                format!("{duration} steps")
            }
            Magic::Rat
            | Magic::Sleep
            | Magic::Poison
            | Magic::Fear
            | Magic::Charm
            | Magic::Confuse => {
                let b = target
                    .filter(|b| {
                        self.behaviors
                            .get(&b.behavior)
                            .is_some_and(|e| e.speaker.is_some())
                    })
                    .ok_or(Error::Target)?;
                let condition = match s.effect {
                    Magic::Rat => Condition::Rat,
                    Magic::Sleep => Condition::Sleep,
                    Magic::Poison => Condition::Poison,
                    Magic::Fear => Condition::Fear,
                    Magic::Charm => Condition::Charm,
                    _ => Condition::Confused,
                };
                world
                    .conditions
                    .entry(b.placement)
                    .or_default()
                    .insert(condition, duration);
                if s.radius > 0 {
                    r.effects.push(Effect::Magic(id));
                }
                format!("{duration} steps")
            }
            Magic::Sight | Magic::Survey | Magic::Reveal => {
                p.conditions.insert(
                    if s.effect == Magic::Survey {
                        Condition::Survey
                    } else {
                        Condition::Sight
                    },
                    duration,
                );
                r.effects.push(Effect::Magic(id));
                format!("{duration} steps")
            }
            Magic::Food => {
                let item = self
                    .items
                    .iter()
                    .find(|(_, i)| i.kind == ItemKind::Food)
                    .map(|(k, _)| *k)
                    .ok_or(Error::Target)?;
                inventory::give(&mut p.inventory, item, n as usize).map_err(|_| Error::Overflow)?;
                "Food created".into()
            }
            Magic::Nullify => {
                p.conditions.clear();
                p.shield = 0;
                p.tint = None;
                world.conditions.clear();
                r.effects.push(Effect::ClearVisual(Default::default()));
                "Magic cleared".into()
            }
            Magic::Travel => {
                if !self.catalogs.locations.contains_key(&s.destination) {
                    return Err(Error::Target);
                }
                r.effects.push(Effect::Destination(s.destination));
                "Travel".into()
            }
            _ => {
                r.effects.push(Effect::Magic(id));
                s.effect.label().into()
            }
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
                self.claim = self.event.speaker.is_none() && self.trigger == Trigger::Interact;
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
                let text = self
                    .ctx
                    .change
                    .map_or_else(|| text.clone(), |c| c.format(text));
                r.message = if let Some(actor) = self.event.speaker {
                    format!(
                        "{} — {text}",
                        self.rules.actors.get(&actor).ok_or(Error::Invalid)?.name
                    )
                } else {
                    text
                };
                r.lines.push(r.message.clone());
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
        let config = self.event.events[&self.trigger]
            .settings
            .get(&node)
            .cloned()
            .unwrap_or_default();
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
            Choice => {
                let answer = self.ask(k.clone());
                if self.report.question.is_some() {
                    self.report.replies = Some(config.replies);
                }
                return Ok(test(answer));
            }
            Active => return Ok(test(p.quests.contains_key(k))),
            Complete => return Ok(test(p.completed.contains(k))),
            Used => return Ok(test(self.ctx.used == Some(n))),
            Missing => return Ok(test(!p.inventory.contains_key(&n))),
            Flag => return Ok(test(p.flags.contains(k))),
            Attribute => {
                let actor = self.rules.actors.get(&p.actor).ok_or(Error::Invalid)?;
                return Ok(test(
                    i32::from(p.stats(actor)[op.extra as usize]) >= op.value,
                ));
            }
            Property => {
                return Ok(test(
                    config
                        .read(self.rules, p, w, self.binding, self.ctx.minute, k)
                        .is_some_and(|v| config.compare.test(v, op.value)),
                ));
            }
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
                r.effects.push(Effect::Move(op.kind, config));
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
                if p.completed.contains(k) {
                    return Ok(Output::Next);
                }
                if !config.objective.is_empty() {
                    p.objectives.insert(k.clone(), config.objective.clone());
                }
                p.quests.entry(k.clone()).or_insert(1);
                r.message = format!("Quest started · {k}");
            }
            Update => {
                if p.completed.contains(k) {
                    return Ok(Output::Next);
                }
                if !config.objective.is_empty() {
                    p.objectives.insert(k.clone(), config.objective.clone());
                }
                p.quests.insert(k.clone(), n);
                r.message = format!("{k} · Stage {n}");
            }
            Finish => {
                p.quests.remove(k).ok_or(Error::Quest)?;
                p.completed.insert(k.clone());
                if !config.objective.is_empty() {
                    p.objectives.insert(k.clone(), config.objective.clone());
                }
                r.message = format!("Completed · {k}");
            }
            Modify => {
                let old = config
                    .read(self.rules, p, w, self.binding, self.ctx.minute, k)
                    .ok_or(Error::Invalid)?;
                let cap = p.stats(&self.rules.actors[&p.actor])[2];
                let max_hp = self
                    .event
                    .speaker
                    .and_then(|a| self.rules.actors.get(&a))
                    .map_or(0, |a| 10 + u32::from(a.attributes[0]));
                config.write(p, w, id, k, old, op.value, [max_hp, cap.into()])?;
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
                let poison = self.player.conditions.contains_key(&Condition::Poison);
                let fee = if poison {
                    config.fees[0]
                } else if self.player.hp == 0 {
                    config.fees[1]
                } else {
                    n
                };
                let prompt = if poison {
                    format!("Cure poison for {fee} gold?")
                } else {
                    format!("Restore health and mana for {fee} gold?")
                };
                if self.ask(prompt) {
                    let n = fee;
                    if poison {
                        self.player.gold = self.player.gold.checked_sub(n).ok_or(Error::Gold)?;
                        self.player.conditions.remove(&Condition::Poison);
                        self.report.message = "Cured".into();
                        return Ok(Output::Next);
                    }
                    let p = &mut self.player;
                    p.gold = p.gold.checked_sub(n).ok_or(Error::Gold)?;
                    p.hp = actor::max_hp(p.xp);
                    p.mp =
                        p.stats(self.rules.actors.get(&p.actor).ok_or(Error::Invalid)?)[2].into();
                    self.report.message = "Health and mana restored".into();
                } else if self.report.question.is_none() {
                    return Err(Error::Declined);
                }
            }
            CastMenu => r.effects.push(Effect::CastMenu),
            Recruit => {
                let actor = self.event.speaker.ok_or(Error::Target)?;
                if self.player.party.contains(&actor) || self.player.actor == actor {
                    return Err(Error::Target);
                }
                if self.ask("Join forces?".into()) {
                    self.player.companions.insert(
                        actor,
                        Companion::recruit(&self.rules.actors[&actor], self.rules),
                    );
                    self.player.party.insert(actor);
                    self.world.hidden.insert(id);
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
                if n == 2 {
                    w.blocking.remove(&id);
                } else {
                    w.blocking.insert(id, n != 0);
                }
            }
            Open => r.effects.push(Effect::Open),
            Travel if config.location != 0 => r.effects.push(Effect::Destination(config.location)),
            Walk if config.location != 0 => r.effects.push(Effect::Move(op.kind, config)),
            Sound if config.cue != 0 => r.effects.push(Effect::Tone(config.cue)),
            Quake if config.cue != 0 || config.strength != 0 || config.duration != 0 => {
                r.effects.push(Effect::Shake(config))
            }
            Travel => r.effects.push(Effect::Travel(n)),
            Walk => r.effects.push(Effect::Walk([op.value, op.extra])),
            Quake => r.effects.push(Effect::Quake),
            Sound => r.effects.push(Effect::Sound(n as u8)),
            Tint => {
                p.tint = Some(n as u8);
                let mut config = config;
                if let Some(c) = self.ctx.change {
                    config.sample = match config.driver {
                        Driver::Previous => c.previous.max(0) as u32,
                        Driver::Current => c.current.max(0) as u32,
                        Driver::Amount => c.previous.abs_diff(c.current),
                        _ => 0,
                    };
                }
                r.effects.push(Effect::Visual(config, n as u8));
            }
            Reset => {
                p.tint = None;
                r.effects.push(Effect::ClearVisual(config));
            }
            Win => {
                p.won = true;
                r.message = "Adventure complete".into();
            }
        }
        Ok(Output::Next)
    }
}

impl Rules {
    /// Trace a single card against the caller's disposable preview snapshot.
    pub fn preview_step(
        &self,
        binding: Binding,
        trigger: Trigger,
        node: Id,
        ctx: &Context,
        p: &mut Player,
        w: &mut Fixtures,
    ) -> Result<Output, Error> {
        let event = self
            .behaviors
            .get(&binding.behavior)
            .ok_or(Error::Invalid)?;
        let step = event
            .events
            .get(&trigger)
            .and_then(|g| g.nodes.get(&node))
            .ok_or(Error::Invalid)?;
        let mut run = Run {
            rules: self,
            event,
            trigger,
            ctx,
            binding,
            player: p.clone(),
            world: w.clone(),
            report: Report::default(),
            answers: 0,
            claim: false,
            seed: ctx.seed,
        };
        let output = run.step(node, step)?;
        if run.report.question.is_some() {
            return Err(Error::Declined);
        }
        *p = run.player;
        *w = run.world;
        Ok(output)
    }
}
