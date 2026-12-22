use rpg_rules::{
    behavior::{Output, OutputPort, Wire},
    encounter::*,
};
use std::collections::BTreeMap;

const B: Binding = Binding {
    behavior: 1,
    placement: 9,
};
fn op(kind: Kind, value: i32) -> Step {
    Step::Op(Operation {
        kind,
        value,
        extra: 0,
        key: "gate".into(),
    })
}
fn wire(node: Id, output: Output, to: Id) -> Wire {
    Wire {
        from: OutputPort { node, output },
        to,
    }
}
fn project(steps: Vec<Step>) -> Rules {
    let nodes = steps
        .into_iter()
        .enumerate()
        .map(|(i, s)| (1 + i as u32, s))
        .collect::<BTreeMap<_, _>>();
    let event = Behavior {
        owner: None,
        speaker: None,
        prompt: "Test".into(),
        events: BTreeMap::from([(
            Trigger::Interact,
            EventGraph {
                settings: Default::default(),
                positions: Default::default(),
                wires: nodes
                    .keys()
                    .map(|&id| wire(id - 1, Output::Next, id))
                    .collect(),
                nodes,
            },
        )]),
    };
    let actor = Actor {
        profile: Default::default(),
        name: "Mage".into(),
        attributes: [8, 9, 10],
        icon: 1,
        spells: Default::default(),
        inventory: Default::default(),
        reward: 0,
        gold: 5,
        reaction: Reaction::Neutral,
        routine: Routine::Guard,
    };
    let item = |price| Item {
        goods: Default::default(),
        name: "Item".into(),
        kind: ItemKind::Potion,
        price,
        power: 4,
        icon: 1,
    };
    Rules {
        catalogs: Default::default(),
        player: 1,
        actors: BTreeMap::from([(1, actor)]),
        items: BTreeMap::from([(1, item(4)), (2, item(7))]),
        spells: BTreeMap::new(),
        behaviors: BTreeMap::from([(1, event)]),
    }
}
#[test]
fn stock_and_choices_validate_again_before_payment() {
    let r = project(vec![
        op(Kind::Set, 0),
        op(Kind::Shop, 1),
        op(Kind::Shop, 2),
        op(Kind::Quake, 0),
    ]);
    let mut p = r.spawn().unwrap();
    let mut w = Fixtures::default();
    let before = p.clone();
    let shop = r
        .execute(B, Trigger::Interact, &Context::default(), &mut w, &mut p)
        .unwrap();
    assert_eq!(shop.stock, [1, 2]);
    assert!(shop.effects.is_empty());
    assert_eq!(p, before);
    let buy = |id| Context {
        purchase: Some(id),
        ..Default::default()
    };
    assert_eq!(
        r.execute(B, Trigger::Interact, &buy(2), &mut w, &mut p),
        Err(Error::Gold)
    );
    assert_eq!(
        r.execute(B, Trigger::Interact, &buy(3), &mut w, &mut p),
        Err(Error::Invalid)
    );
    assert_eq!(p, before);
    let sale = r
        .execute(B, Trigger::Interact, &buy(1), &mut w, &mut p)
        .unwrap();
    assert_eq!(sale.effects, [Effect::Quake]);
    assert_eq!(p.inventory[&1], 1);
    assert!(p.flags.contains("gate"));
    assert_eq!(p.gold, 1);
}
#[test]
fn milestones_are_private_and_survive_checkpoints() {
    let r = project(vec![
        op(Kind::Xp, 100),
        op(Kind::Gold, 7),
        op(Kind::Modify, -2),
    ]);
    let mut p = r.spawn().unwrap();
    let mut w = Fixtures::default();
    r.interact(B, &mut w, &mut p).unwrap();
    let mut p: Player = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    r.interact(B, &mut w, &mut p).unwrap();
    assert_eq!((p.xp, p.gold, p.properties["gate"]), (100, 12, -4));
    let mut other = r.spawn().unwrap();
    r.interact(B, &mut w, &mut other).unwrap();
    assert_eq!(other.xp, 100);
    r.interact(Binding { placement: 10, ..B }, &mut w, &mut p)
        .unwrap();
    assert_eq!(p.xp, 200);
}
#[test]
fn failed_payment_rolls_back_quests_rewards_and_public_changes() {
    let r = project(vec![
        op(Kind::Start, 1),
        op(Kind::Finish, 1),
        op(Kind::SetReaction, 2),
        op(Kind::Blocking, 1),
        op(Kind::Gold, 7),
        op(Kind::Damage, 4),
        Step::TakeItem { item: 1 },
    ]);
    let mut p = r.spawn().unwrap();
    let mut w = Fixtures::default();
    assert_eq!(r.interact(B, &mut w, &mut p), Err(Error::MissingItem(1)));
    assert_eq!(p, r.spawn().unwrap());
    assert_eq!(w, Fixtures::default());
    p.inventory.insert(1, 1);
    r.interact(B, &mut w, &mut p).unwrap();
    assert_eq!(p.hp, 16);
    assert!(p.completed.contains("gate"));
    assert_eq!(w.reactions[&9], Reaction::Hostile);
    assert!(w.blocking[&9]);
}
#[test]
fn time_windows_cross_midnight_and_every_event_is_validated() {
    let mut r = project(vec![
        Step::Op(Operation {
            kind: Kind::Hours,
            value: 21,
            extra: 5,
            key: String::new(),
        }),
        Step::Say("night".into()),
        Step::Say("day".into()),
    ]);
    let e = r.behaviors.get_mut(&1).unwrap();
    let g = e.events.get_mut(&Trigger::Interact).unwrap();
    g.wires = vec![
        wire(0, Output::Next, 1),
        wire(1, Output::Yes, 2),
        wire(1, Output::No, 3),
    ];
    let mut enter = g.clone();
    enter.wires.pop();
    e.events.insert(Trigger::Enter, enter);
    assert!(e.validate().is_err());
    let enter = e.events.get_mut(&Trigger::Enter).unwrap();
    enter.wires.push(wire(1, Output::No, 3));
    enter.positions.insert(1, [82, 46]);
    e.events
        .get_mut(&Trigger::Interact)
        .unwrap()
        .nodes
        .insert(2, Step::Say("hello".into()));
    let r: Rules = serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
    assert_eq!(
        r.behaviors[&1].events[&Trigger::Enter].positions[&1],
        [82, 46]
    );
    assert!(
        r.behaviors[&1].events[&Trigger::Interact]
            .positions
            .is_empty()
    );
    assert_eq!(
        r.interact(B, &mut Fixtures::default(), &mut r.spawn().unwrap()),
        Ok(Outcome::Message("hello".into()))
    );
    assert!(r.valid());
    for (hour, label) in [(0, "night"), (5, "day"), (20, "day"), (21, "night")] {
        let ctx = Context {
            minute: hour * 60,
            ..Default::default()
        };
        let report = r
            .execute(
                B,
                Trigger::Enter,
                &ctx,
                &mut Fixtures::default(),
                &mut r.spawn().unwrap(),
            )
            .unwrap();
        assert_eq!(report.message, label);
    }
}

#[test]
fn same_card_id_can_award_once_per_event_and_empty_handlers_are_safe() {
    let mut r = project(vec![op(Kind::Gold, 3)]);
    let b = r.behaviors.get_mut(&1).unwrap();
    b.events
        .insert(Trigger::Look, b.events[&Trigger::Interact].clone());
    b.events.insert(Trigger::Talk, EventGraph::default());
    assert!(r.valid());
    let mut p = r.spawn().unwrap();
    let mut w = Fixtures::default();
    let start = p.gold;
    for t in [
        Trigger::Talk,
        Trigger::Look,
        Trigger::Interact,
        Trigger::Look,
        Trigger::Interact,
    ] {
        r.execute(B, t, &Context::default(), &mut w, &mut p)
            .unwrap();
    }
    assert_eq!(p.gold, start + 6);
    assert_eq!(
        r.execute(B, Trigger::Search, &Context::default(), &mut w, &mut p),
        Err(Error::Invalid)
    );
}

#[test]
fn cast_hook_sees_prior_steps_and_rolls_back_with_the_outer_event() {
    let r = project(vec![
        Step::GiveItem { item: 1, count: 2 },
        Step::Cast { spell: 9 },
        Step::TakeItem { item: 2 },
    ]);
    let mut p = r.spawn().unwrap();
    let mut w = Fixtures::default();
    let original = p.clone();
    let cast = |id, player: &mut Player, fixtures: &mut Fixtures| {
        assert_eq!(id, 9);
        assert_eq!(player.inventory[&1], 2);
        player.remove(1, 1)?;
        fixtures.unlocked.insert(B.placement);
        Ok(Report {
            effects: vec![Effect::Quake],
            ..Default::default()
        })
    };
    assert_eq!(
        r.execute_with_cast(
            B,
            Trigger::Interact,
            &Context::default(),
            &mut w,
            &mut p,
            cast
        ),
        Err(Error::MissingItem(2))
    );
    assert_eq!(p, original);
    assert_eq!(w, Fixtures::default());
    p.inventory.insert(2, 1);
    let result = r
        .execute_with_cast(
            B,
            Trigger::Interact,
            &Context::default(),
            &mut w,
            &mut p,
            cast,
        )
        .unwrap();
    assert_eq!(p.inventory[&1], 1);
    assert!(w.unlocked.contains(&B.placement));
    assert_eq!(result.effects, [Effect::Quake]);
}
