use rpg_rules::{
    activation::{Step, run},
    behavior::{Output, OutputPort},
    magic::{Aim, InitialAction, PartyMagic, Preset, SpellEffect},
    shared::Shared,
};

#[derive(Clone, Default, Debug, PartialEq, Eq)]
struct Game {
    flags: Shared<Vec<u32>>,
    islands: Shared<Vec<String>>,
    paid: u32,
}

fn play(live: &mut Game, nodes: &[Step], fail_payment: bool) -> Result<(), String> {
    let mut trace = vec![];
    let result = run(
        live,
        |port| (port.node < nodes.len() as u32).then_some(port.node + 1),
        |draft| {
            draft.flags.push(0);
            Ok(())
        },
        |draft, id| {
            draft.flags.push(id);
            Ok(nodes[id as usize - 1].clone())
        },
        |draft| {
            draft.paid += 1;
            Ok(())
        },
        |draft| {
            draft.paid += 1;
            if fail_payment {
                Err("Missing reagent".into())
            } else {
                Ok(())
            }
        },
        Some(&mut trace),
    );
    assert_eq!(trace.first(), Some(&(0, Some(Output::Next))));
    if matches!(nodes.last(), Some(Step::Cancel(_))) {
        assert_eq!(trace.last(), Some(&(nodes.len() as u32, None)));
    }
    result
}

#[test]
fn a_complete_path_pays_once_with_or_without_a_builtin() {
    let next = Step::Continue(Output::Next);
    for mid in [next.clone(), Step::BuiltIn] {
        let mut game = Game::default();
        let original = game.clone();
        play(&mut game, &[next.clone(), mid, next.clone()], false).unwrap();
        assert_eq!(game.paid, 1);
        assert_eq!(&*game.flags, &[0, 1, 2, 3]);
        assert!(original.flags.is_empty());
        assert!(std::ptr::eq(&*game.islands, &*original.islands));
        let bytes = serde_json::to_string(&game.flags).unwrap();
        assert_eq!(bytes, "[0,1,2,3]");
        assert_eq!(
            serde_json::from_str::<Shared<Vec<u32>>>(&bytes).unwrap(),
            game.flags
        );
    }
}

#[test]
fn rejected_paths_undo_preparation_effects_and_payment() {
    let mut game = Game::default();
    let original = game.clone();
    for (path, error) in [
        (vec![Step::BuiltIn, Step::Cancel("Locked".into())], "Locked"),
        (vec![Step::Cancel(" ".into())], "Cancelled"),
        (
            vec![Step::BuiltIn, Step::BuiltIn],
            "Run the built-in effect only once",
        ),
        (vec![Step::Continue(Output::Next)], "Missing reagent"),
        (vec![], "Incomplete script"),
    ] {
        assert_eq!(play(&mut game, &path, true).unwrap_err(), error);
        assert_eq!(game, original);
        assert!(std::ptr::eq(&*game.flags, &*original.flags));
    }
}

#[test]
fn branch_choices_and_cycles_use_the_same_runner() {
    for cycle in [false, true] {
        let mut value = 0;
        let mut trace = vec![];
        let result = run(
            &mut value,
            |OutputPort { node, output }| match (node, output) {
                (0, Output::Next) => Some(1),
                (1, Output::No) => Some(3),
                (3, Output::Next) if cycle => Some(1),
                _ => None,
            },
            |_| Ok(()),
            |n, id| {
                *n += id;
                Ok(Step::Continue(if id == 1 {
                    Output::No
                } else {
                    Output::Next
                }))
            },
            |_| unreachable!(),
            |n| {
                *n += 10;
                Ok(())
            },
            Some(&mut trace),
        );
        assert_eq!(
            trace,
            [
                (0, Some(Output::Next)),
                (1, Some(Output::No)),
                (3, Some(Output::Next))
            ]
        );
        assert_eq!(result.is_err(), cycle);
        assert_eq!(value, if cycle { 0 } else { 14 });
    }
}

#[test]
fn presets_generate_editable_target_compatible_actions() {
    assert_eq!(Preset::ALL.len(), 52);
    for preset in Preset::ALL {
        let effect = preset.effect();
        assert!(effect.valid());
        if let InitialAction::Magic(action) = effect.initial_action().unwrap() {
            assert!(action.allowed(effect));
            assert!(effect.templates().any(|t| t.label() == action.label()));
        }
    }
    assert_eq!(
        Preset::Heal.effect().initial_action(),
        Some(InitialAction::HealTarget(8))
    );
    let mut fire = Preset::Fireball.effect();
    assert!(fire.allowed(SpellEffect::Script(Aim::Enemy)));
    assert!(!fire.allowed(SpellEffect::Script(Aim::Party)));
    *fire.settings()[0].1 = 13;
    assert_eq!(
        fire,
        SpellEffect::Strike {
            damage: 13,
            radius: 0
        }
    );
    *fire.settings()[1].1 = 33;
    assert!(!fire.valid());
    let mut party = PartyMagic::default();
    assert!(party.apply(Preset::Light.effect(), 10, 0));
    assert_eq!(party.light_until, 23);
    assert!(party.apply(Preset::Protection.effect(), 10, 0));
    assert_eq!(party.ward_until, 16);
    assert!(party.apply(Preset::Quickness.effect(), 10, 2));
    assert_eq!(party.haste, Some((2, false)));
    assert!(!party.apply(Preset::Blink.effect(), 10, 0));
}
