use rpg_rules::behavior::{
    Output::{self, *},
    OutputPort, Wire, connect, disconnect, validate, wire,
};

fn outputs(node: u32) -> &'static [Output] {
    if node == 1 { &[Yes, No] } else { &[Next] }
}

#[test]
fn editing_replaces_only_one_branch_and_preserves_published_port_names() {
    let mut wires = vec![];
    let root = OutputPort {
        node: 0,
        output: Next,
    };
    let yes = OutputPort {
        node: 1,
        output: Yes,
    };
    let no = OutputPort {
        node: 1,
        output: No,
    };
    connect(&mut wires, root, 1);
    connect(&mut wires, yes, 2);
    connect(&mut wires, no, 3);
    assert_eq!(
        serde_json::to_string(&wires[2]).unwrap(),
        r#"{"from":{"node":1,"output":"No"},"to":3}"#
    );
    assert!(validate(0, 1..=3, &wires, outputs).is_ok());
    connect(&mut wires, no, 2);
    assert_eq!(wire(&wires, yes).unwrap().to, 2);
    assert_eq!(wires.len(), 3);
    assert!(validate(0, 1..=3, &wires, outputs).is_err());
    assert!(validate(0, 1..=2, &wires, outputs).is_ok());
    disconnect(&mut wires, no);
    assert!(validate(0, 1..=2, &wires, outputs).is_err());
}

#[test]
fn validation_checks_the_unplayed_branch_and_rejects_ambiguous_wires() {
    let mut wires = vec![];
    for (node, output, to) in [(0, Next, 1), (1, Yes, 2), (1, No, 3), (3, Next, 1)] {
        connect(&mut wires, OutputPort { node, output }, to);
    }
    assert!(validate(0, 1..=3, &wires, outputs).is_err());
    connect(
        &mut wires,
        OutputPort {
            node: 3,
            output: Next,
        },
        2,
    );
    assert!(validate(0, 1..=3, &wires, outputs).is_ok());
    wires.push(Wire {
        from: OutputPort {
            node: 1,
            output: No,
        },
        to: 2,
    });
    assert!(validate(0, 1..=3, &wires, outputs).is_err());
}
