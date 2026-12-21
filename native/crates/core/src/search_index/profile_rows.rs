// SPDX-License-Identifier: GPL-3.0-only

//! Rows from a profile: its actions, their targets, the plug-in links.

use super::*;

// ---- rows from a profile ------------------------------------------------------------

/// Quick-filter kind of a target (`TARGET_KINDS`; a new target kind adds its line here).
fn target_kind(target: &Target) -> Option<&'static str> {
    match target {
        Target::Vjoy(..) => Some("vjoy"),
        Target::Xbox(..) => Some("xbox"),
        Target::OscOut(..) => Some("osc"),
        Target::Mouse(..) => Some("mouse"),
        Target::Mode(..) => Some("mode"),
        _ => None,
    }
}

/// Quick-filter kind of a device (`DEVICE_KINDS`): only its built-in id decides, with no
/// name given.
fn device_kind(guid: &str) -> Option<&'static str> {
    match DeviceKind::of_fixed_id(guid) {
        Some(DeviceKind::Keyboard) => Some("key"),
        Some(DeviceKind::Osc) => Some("osc"),
        _ => None,
    }
}

/// The kinds a row is found under: always action, plus name, device kinds and target kinds.
pub(super) fn kinds(device_guid: &str, custom: &str, keys: &[Target]) -> Vec<String> {
    let mut found: BTreeSet<&str> = BTreeSet::from(["action"]);
    if !custom.is_empty() {
        found.insert("name");
    }
    found.extend(device_kind(device_guid));
    for key in keys {
        if let Some(kind) = target_kind(key) {
            found.insert(kind);
        } else if let Target::Input(guid, ..) = key {
            found.extend(device_kind(guid));
        }
    }
    found.into_iter().map(str::to_owned).collect()
}

/// Bindings text without the can't-send mark: the index keeps plain facts;
/// only Health shows what can't be sent (01 S197).
pub(super) fn plain(text: &str) -> String {
    text.replace(&format!("{CANT_SEND} "), "")
        .replace(CANT_SEND, "")
}

/// The root property that links a binding to a program command (`plugin-command`, 15 S10).
const PLUGIN_COMMAND: &str = "plugin-command";

type LinkKey = (String, i64, IdKey, String, usize);

/// Each binding's plugin link, by device, input type, input id, mode and binding index: the
/// key a row has, so a row finds its binding's link without the walk knowing of links.
fn plugin_links(profile: &Profile) -> HashMap<LinkKey, Link> {
    let mut links = HashMap::new();
    for item in &profile.inputs {
        let Ok(kind) = InputType::from_name(&item.input_type) else {
            continue;
        };
        for (index, binding) in item.bindings.iter().enumerate() {
            let link = profile
                .action(&binding.root_action)
                .and_then(|root| crate::usages::actions::prop(root, PLUGIN_COMMAND))
                .and_then(|value| Link::from_property(value.trim()));
            if let Some(link) = link {
                links.insert(
                    (
                        guid_key(&item.device_id),
                        refs::type_number(kind),
                        crate::usages::input_id_of(item),
                        item.mode.clone(),
                        index,
                    ),
                    link,
                );
            }
        }
    }
    links
}

/// Every action of every binding in a profile as rows (`profile_rows`). The usages walk
/// yields, per binding, each action's declared uses followed by its uses-action, then the
/// binding's reads-input and one inherited use per child mode that runs it: those rows
/// again, seen in the child mode. `device_name`: one name for every row (a configuration's
/// device), "" for each input's own.
pub fn profile_rows(
    profile: &Profile,
    facts: &dyn UsageFacts,
    source: &str,
    source_name: &str,
    source_path: &str,
    device_name: &str,
) -> Vec<SearchRow> {
    let custom = custom_names(profile);
    let links = plugin_links(profile);
    let mut ids: HashMap<String, Option<(u16, u16)>> = HashMap::new();
    let labels = HeldLabels {
        facts,
        held: profile,
    };
    let mut rows: Vec<SearchRow> = Vec::new();
    let mut pending: Vec<Ref> = Vec::new();
    let mut binding: Vec<(Usage, Vec<Ref>)> = Vec::new();
    // Where the last binding's rows start and end (its inherited copies follow).
    let mut last = (0, 0);

    for item in iter_usages(profile, facts) {
        let role = item.usage.role;
        if role == "uses-action" {
            binding.push((item.usage, std::mem::take(&mut pending)));
        } else if role == "reads-input" {
            if let Some(first) = pending.first() {
                // The root's own uses, with no action of its own.
                let mut usage = item.usage.clone();
                usage.role = first.usage.role;
                binding.push((usage, std::mem::take(&mut pending)));
            }
            last.0 = rows.len();
            for (action, declared) in binding.drain(..) {
                let name = if device_name.is_empty() {
                    action.device_name.clone()
                } else {
                    device_name.to_owned()
                };
                let cname = custom
                    .get(&name_key(
                        &action.device_guid,
                        action.input_type,
                        &action.input_id,
                        &action.mode,
                    ))
                    .cloned()
                    .unwrap_or_default();
                let keys: Vec<Target> = declared.iter().map(|r| r.target.clone()).collect();
                let key_values: Vec<TargetKey> = keys
                    .iter()
                    .map(|k| match k.to_value() {
                        Value::Array(parts) => parts,
                        other => vec![other],
                    })
                    .collect();
                let role = declared
                    .first()
                    .map_or(action.role, |first| first.usage.role);
                let link = links
                    .get(&(
                        guid_key(&action.device_guid),
                        action.input_type,
                        action.input_id.clone(),
                        action.mode.clone(),
                        action.binding_index,
                    ))
                    .cloned();
                let vid_pid = *ids
                    .entry(guid_key(&action.device_guid))
                    .or_insert_with(|| facts.device_ids(&action.device_guid));
                rows.push(SearchRow {
                    link,
                    vid_pid,
                    stamp_ms: None,
                    source: source.to_owned(),
                    source_name: source_name.to_owned(),
                    source_path: source_path.to_owned(),
                    kinds: kinds(&action.device_guid, &cname, &keys),
                    device_guid: action.device_guid.clone(),
                    device_name: name,
                    mode: action.mode.clone(),
                    input_type: action.input_type,
                    input_id: action.input_id.clone(),
                    input_label: action.input_label.clone(),
                    custom_name: cname,
                    action_tag: action.action_tag.clone(),
                    action_name: action
                        .path
                        .last()
                        .cloned()
                        .unwrap_or_else(|| action.action_tag.clone()),
                    text: plain(&item.usage.text),
                    targets: key_values
                        .iter()
                        .map(|key| plain(&display(key, &labels)))
                        .collect(),
                    target_keys: keys,
                    key_values,
                    role: role.to_owned(),
                    binding_index: action.binding_index,
                    path: action.path.clone(),
                    notes: action.texts.clone(),
                    unlinked: action.unlinked.clone(),
                    inherited_from: String::new(),
                    references: declared
                        .iter()
                        .map(|r| Reference {
                            role: r.usage.role,
                            target: r.target.clone(),
                            text: r.usage.text.clone(),
                            not_found: r.usage.not_found,
                            where_: Vec::new(),
                            why: r.usage.why.clone(),
                        })
                        .collect(),
                });
            }
            last.1 = rows.len();
        } else if role == "inherited" {
            let Target::Mode(child) = &item.target else {
                continue;
            };
            for index in last.0..last.1 {
                let row = &rows[index];
                let cname = custom
                    .get(&name_key(
                        &row.device_guid,
                        row.input_type,
                        &row.input_id,
                        child,
                    ))
                    .cloned()
                    .unwrap_or_else(|| row.custom_name.clone());
                let mut copy = row.clone();
                copy.inherited_from = std::mem::replace(&mut copy.mode, child.clone());
                copy.kinds = kinds(&copy.device_guid, &cname, &copy.target_keys);
                copy.custom_name = cname;
                rows.push(copy);
            }
        } else if !BINDING_ROLES.contains(&role) {
            pending.push(item);
        }
    }
    rows
}
