// SPDX-License-Identifier: GPL-3.0-only

//! `testdata/expected.json` holds saved answers, kept by hand
//! from the old program's `InputItemBindingModel` over `actions_all.xml` and a fake profile: every
//! binding's tree, children, containers, `can_move_action` answers, and a seeded run of
//! moves, removals and insertions. The same steps run here over the Rust profile model.

use serde_json::Value;

use super::*;
use crate::profile_model::LoadContext;

const EXPECTED: &str = include_str!("testdata/expected.json");
const ACTIONS_ALL: &str = include_str!("../../../../../test/golden_files/profile/actions_all.xml");

fn load(text: &str) -> ProfileModel {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    ProfileModel::load(text, None, &LoadContext::default()).unwrap()
}

/// `GremlinError: 'text'` as the old program printed it, as the Rust error's text.
fn py_error_text(recorded: &str) -> String {
    let (_, rest) = recorded.split_once(": ").unwrap();
    rest.trim_matches('\'').to_owned()
}

fn rust_state(model: &ProfileModel, tree: &ActionTree) -> Value {
    let nodes: Vec<Value> = tree
        .nodes()
        .iter()
        .map(|n| {
            let last = match tree.is_last_in_container(n.index) {
                Ok(b) => Value::Bool(b),
                Err(e) => Value::String(format!("no such part: {e}")),
            };
            serde_json::json!([
                n.index,
                n.parent,
                n.container,
                n.container_index,
                n.action,
                last
            ])
        })
        .collect();
    let mut children = serde_json::Map::new();
    let mut containers = serde_json::Map::new();
    for n in tree.nodes() {
        let action = model.action(&n.action).unwrap();
        let mut sels = selectors(action);
        let lists: Vec<Value> = sels
            .iter()
            .map(|s| serde_json::json!([s, container_ids(model, action, s).unwrap()]))
            .collect();
        containers.insert(n.action.clone(), Value::Array(lists));
        sels.push("bogus".to_owned());
        for s in sels {
            children.insert(
                format!("{}|{s}", n.index),
                serde_json::json!(tree.child_actions(n.index, &s)),
            );
        }
    }
    let mut library: Vec<String> = model
        .library()
        .iter()
        .filter_map(|a| a.attribute("id").map(str::to_owned))
        .collect();
    library.sort();
    serde_json::json!({
        "tree": nodes,
        "children": children,
        "containers": containers,
        "library": library,
    })
}

fn same(what: &str, got: &Value, want: &Value) {
    for key in ["tree", "children", "containers", "library"] {
        assert_eq!(got[key], want[key], "{what}: {key}");
    }
}

fn can_move_all(model: &ProfileModel, tree: &ActionTree) -> String {
    let n = tree.nodes().len() as i64;
    let mut bits = String::new();
    for s in -1..=n {
        for t in -1..=n {
            let mut sels: Vec<Option<String>> = vec![None];
            if (0..n).contains(&t) {
                let action = model.action(&tree.nodes()[t as usize].action).unwrap();
                sels.extend(selectors(action).into_iter().map(Some));
            }
            sels.push(Some("bogus".to_owned()));
            for c in sels {
                bits.push(if tree.can_move(model, s, t, c.as_deref()) {
                    '1'
                } else {
                    '0'
                });
            }
        }
    }
    bits
}

fn replay(text: &str, run: &Value) -> usize {
    let mut model = load(text);
    let mut steps = 0;
    for (b, binding) in run["bindings"].as_array().unwrap().iter().enumerate() {
        let root = binding["root"].as_str().unwrap();
        let mut tree = ActionTree::build(&model, root);
        same(
            &format!("binding {b} start"),
            &rust_state(&model, &tree),
            &binding["start"],
        );
        assert_eq!(
            can_move_all(&model, &tree),
            binding["can_move"].as_str().unwrap(),
            "binding {b} can_move"
        );
        let err = tree.remove_action(&mut model, 0, true, true).unwrap_err();
        assert_eq!(
            err.to_string(),
            py_error_text(binding["remove_root"].as_str().unwrap())
        );
        assert_eq!(
            tree.node(99).unwrap_err().to_string(),
            py_error_text(binding["missing"].as_str().unwrap())
        );
        for (i, step) in binding["steps"].as_array().unwrap().iter().enumerate() {
            let op = step["op"].as_array().unwrap();
            let what = format!("binding {b} step {i} {op:?}");
            let result = match op[0].as_str().unwrap() {
                "skip" | "loop" => continue,
                "move" => tree.move_action(
                    &mut model,
                    op[1].as_i64().unwrap(),
                    op[2].as_i64().unwrap(),
                    op[3].as_str(),
                ),
                "remove" => {
                    tree.remove_action(&mut model, op[1].as_u64().unwrap() as usize, true, true)
                }
                "insert" => {
                    let parent = tree.nodes()[op[1].as_u64().unwrap() as usize]
                        .action
                        .clone();
                    let r = insert_action(
                        &mut model,
                        &parent,
                        op[3].as_str().unwrap(),
                        op[2].as_str().unwrap(),
                        Insertion::Append,
                        None,
                    );
                    tree.rebuild(&model);
                    r
                }
                other => panic!("unknown op {other}"),
            };
            match (&result, step.get("error")) {
                (Ok(()), None) => {}
                (Err(e), Some(want)) => {
                    assert_eq!(
                        e.to_string(),
                        py_error_text(want.as_str().unwrap()),
                        "{what}"
                    )
                }
                _ => panic!("{what}: got {result:?}, Python {:?}", step.get("error")),
            }
            same(&what, &rust_state(&model, &tree), step);
            steps += 1;
        }
    }
    steps
}

#[test]
fn the_known_tags_are_pythons_plugins() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let tags: Vec<&str> = expected["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap())
        .collect();
    assert_eq!(tags, KNOWN_TAGS.to_vec());
}

#[test]
fn every_binding_of_actions_all_matches_python() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let steps = replay(ACTIONS_ALL, &expected["actions_all"]);
    assert!(steps > 50, "only {steps} steps compared");
}

#[test]
fn the_fake_profile_matches_python() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let steps = replay(expected["fake"].as_str().unwrap(), &expected["fake_run"]);
    assert!(steps > 5, "only {steps} steps compared");
}

const FAKE_IDS: [&str; 2] = [
    "a0000000-0000-4000-8000-000000000001",
    "c0000000-0000-4000-8000-000000000001",
];

#[test]
fn a_chains_selectors_count_its_sequences_not_their_numbers() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut model = load(expected["fake"].as_str().unwrap());
    let chain = model.action(FAKE_IDS[1]).unwrap();
    assert_eq!(selectors(chain), ["0", "1"]);
    // "1" is <chain-3>; an insert there lands in that element.
    insert_action(
        &mut model,
        FAKE_IDS[1],
        "b0000000-0000-4000-8000-000000000009",
        "1",
        Insertion::Prepend,
        None,
    )
    .unwrap();
    let chain = model.action(FAKE_IDS[1]).unwrap();
    let three = chain.child("chain-3").unwrap();
    assert_eq!(
        three.elements().next().unwrap().text().unwrap(),
        "b0000000-0000-4000-8000-000000000009"
    );
}

#[test]
fn a_move_that_would_put_an_action_inside_itself_is_refused() {
    // Root: [Tempo X, Chain C(0: [X])]; X is used twice. Moving C into X's "short" passes
    // The old program's check (X at node 1 is not inside C there) but puts C inside itself through
    // X (the old check allowed it, and the tree build then never ended).
    let xml = r#"<?xml version="1.0" ?>
<profile version="16">
    <inputs>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <action-configuration>
                <root-action>a0000000-0000-4000-8000-000000000001</root-action>
                <behavior>button</behavior>
            </action-configuration>
        </input>
    </inputs>
    <settings>
        <startup-mode>Default</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
        <macro-delay-source>options</macro-delay-source>
    </settings>
    <modes><mode>Default</mode></modes>
    <library>
        <action id="c0000000-0000-4000-8000-000000000002" type="tempo">
            <short-actions/>
            <long-actions/>
            <property type="float"><name>threshold</name><value>0.5</value></property>
            <property type="string"><name>activate-on</name><value>release</value></property>
        </action>
        <action id="c0000000-0000-4000-8000-000000000001" type="chain">
            <chain-0><action-id>c0000000-0000-4000-8000-000000000002</action-id></chain-0>
            <property type="float"><name>timeout</name><value>0.0</value></property>
        </action>
        <action id="a0000000-0000-4000-8000-000000000001" type="root">
            <actions>
                <action-id>c0000000-0000-4000-8000-000000000002</action-id>
                <action-id>c0000000-0000-4000-8000-000000000001</action-id>
            </actions>
        </action>
    </library>
</profile>
"#;
    let mut model = load(xml);
    let mut tree = ActionTree::build(&model, FAKE_IDS[0]);
    // 0 root, 1 tempo, 2 chain, 3 tempo (inside the chain).
    assert_eq!(tree.nodes().len(), 4);
    assert!(
        tree.can_move(&model, 2, 1, Some("short")),
        "Python allows it"
    );
    let before = model.library().to_vec();
    let err = tree
        .move_action(&mut model, 2, 1, Some("short"))
        .unwrap_err();
    assert!(err.to_string().contains("inside itself"), "{err}");
    assert_eq!(model.library(), &before[..], "nothing changed");
}

#[test]
fn an_unknown_type_takes_no_new_action_but_gives_one_up() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut model = load(expected["fake"].as_str().unwrap());
    let unknown = "c0000000-0000-4000-8000-000000000003";
    let err = insert_action(
        &mut model,
        unknown,
        "b0000000-0000-4000-8000-000000000009",
        "children",
        Insertion::Append,
        None,
    )
    .unwrap_err();
    assert!(err.to_string().contains("takes no new actions"), "{err}");
    assert_eq!(
        remove_action(&mut model, unknown, "children", 1).unwrap(),
        "b0000000-0000-4000-8000-000000000001"
    );
    let action = model.action(unknown).unwrap();
    assert_eq!(
        container_ids(&model, action, "children").unwrap(),
        ["b0000000-0000-4000-8000-000000000003"]
    );
    assert!(action.child("more").unwrap().elements().next().is_none());
}
