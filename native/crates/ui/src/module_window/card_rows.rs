// SPDX-License-Identifier: GPL-3.0-only

//! One Home card ([`Card`]) and the rules that fill it in: the wires' target text, the
//! can't-send line and tip, the vJoy states and the card status.

use super::*;

/// One Home card (`ModuleRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub slug: String,
    /// The shown name: the user's name for the device, else `raw_name`.
    pub name: String,
    /// Names the module file.
    pub raw_name: String,
    pub name_key: String,
    pub guid: String,
    pub direction: String,
    pub status: String,
    pub damaged: String,
    pub bus: String,
    pub buttons: i64,
    pub axes: i64,
    pub hats: i64,
    pub photo: String,
    pub is_stub: bool,
    pub is_module: bool,
    pub tab: String,
    pub target: String,
    pub vid: String,
    pub pid: String,
    pub last_friendly: String,
    pub last_hardware: String,
    pub vjoy_id: i64,
    pub cant_send_count: i64,
    pub cant_send_tip: String,
    /// A vJoy card's own state (03 S159): "unclaimed", "no-module", "none-yet" or "".
    pub vjoy_state: String,
    /// "unclaimed": how many outputs are used but not claimed; "no-module": how many bindings send.
    pub vjoy_count: i64,
    pub vjoy_tip: String,
    pub has_image: bool,
    /// False for the card of a device seen before that is not plugged in (03 S96).
    pub connected: bool,
    /// The Xbox card only: Xbox output is switched off (03 S143). Greyed, tagged Off.
    pub output_off: bool,
}

impl Default for Card {
    fn default() -> Self {
        Self {
            slug: String::new(),
            name: String::new(),
            raw_name: String::new(),
            name_key: String::new(),
            guid: String::new(),
            direction: "source".into(),
            status: "Stub".into(),
            damaged: String::new(),
            bus: "DirectInput".into(),
            buttons: 0,
            axes: 0,
            hats: 0,
            photo: String::new(),
            is_stub: true,
            is_module: false,
            tab: "physical".into(),
            target: String::new(),
            vid: String::new(),
            pid: String::new(),
            last_friendly: String::new(),
            last_hardware: String::new(),
            vjoy_id: 0,
            cant_send_count: 0,
            cant_send_tip: String::new(),
            vjoy_state: String::new(),
            vjoy_count: 0,
            vjoy_tip: String::new(),
            has_image: false,
            connected: true,
            output_off: false,
        }
    }
}

impl Card {
    /// The device name as its module file and vJoy number know it.
    pub fn raw(&self) -> &str {
        if self.raw_name.is_empty() {
            &self.name
        } else {
            &self.raw_name
        }
    }
}

/// A profile wire: (source guid key, "vjoy" or "xbox", vJoy id or pad).
pub type Wire = (String, String, i64);

/// The names bound to each source guid and each destination key.
pub type Bound = BTreeMap<String, Vec<String>>;

/// `collect_bound_names`: the profile's wires as unique device names per source guid and
/// destination key (`xbox`, `vjoy:<id>`).
pub fn collect_bound_names(
    source_guid_to_name: &BTreeMap<String, String>,
    dest_vjoy_to_name: &BTreeMap<i64, String>,
    xbox_name: &str,
    maps: &[Wire],
) -> (Bound, Bound) {
    let mut src_bound = Bound::new();
    let mut dest_bound = Bound::new();
    fn add(bucket: &mut Bound, key: &str, value: &str) {
        if key.is_empty() || value.is_empty() {
            return;
        }
        let items = bucket.entry(key.to_string()).or_default();
        if !items.iter().any(|v| v == value) {
            items.push(value.to_string());
        }
    }
    for (guid, kind, dest_id) in maps {
        let src_name = source_guid_to_name.get(guid).map_or("", String::as_str);
        let (dest_name, dest_key) = if kind == "xbox" {
            let name = if xbox_name.is_empty() {
                "Xbox 360 Controller"
            } else {
                xbox_name
            };
            (name.to_string(), "xbox".to_string())
        } else {
            (
                dest_vjoy_to_name
                    .get(dest_id)
                    .cloned()
                    .unwrap_or_else(|| format!("vJoy {dest_id}")),
                format!("vjoy:{dest_id}"),
            )
        };
        add(&mut src_bound, guid, &dest_name);
        add(&mut dest_bound, &dest_key, src_name);
    }
    (src_bound, dest_bound)
}

/// `apply_bound_targets`: sets each card's `target` text from the profile's wires.
pub fn apply_bound_targets(rows: &mut [Card], maps: &[Wire]) {
    let mut guid_to_name: BTreeMap<String, String> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.direction == "source") {
        guid_to_name.insert(modules::guid_key(&row.guid), row.name.clone());
    }
    let mut vjoy_to_name: BTreeMap<i64, String> = BTreeMap::new();
    let mut xbox_name = String::new();
    for row in rows.iter().filter(|r| r.direction == "dest") {
        let raw = row.raw();
        if row.tab == "xbox" || modules::is_gremlin_xbox_name(raw) {
            xbox_name = row.name.clone();
            continue;
        }
        let vjoy_id = i64::from(modules::vjoy_id_from_name(raw));
        if vjoy_id != 0 {
            vjoy_to_name.insert(vjoy_id, row.name.clone());
        }
    }
    let (src_bound, dest_bound) =
        collect_bound_names(&guid_to_name, &vjoy_to_name, &xbox_name, maps);
    let none: Vec<String> = Vec::new();
    for row in rows.iter_mut() {
        let raw = row.raw().to_string();
        let names: &Vec<String> = if row.direction == "source" {
            src_bound
                .get(&modules::guid_key(&row.guid))
                .unwrap_or(&none)
        } else if row.tab == "xbox" || modules::is_gremlin_xbox_name(&raw) {
            dest_bound.get("xbox").unwrap_or(&none)
        } else {
            let vjoy_id = i64::from(modules::vjoy_id_from_name(&raw));
            if vjoy_id != 0 {
                dest_bound.get(&format!("vjoy:{vjoy_id}")).unwrap_or(&none)
            } else {
                &none
            }
        };
        // Spaces kept in a module file's name ("EVO OT L  ") don't show.
        row.target = names
            .iter()
            .map(|n| squeeze(n))
            .collect::<Vec<_>>()
            .join(", ");
    }
}

/// A binding whose output cannot be sent (the output module's cant-send list).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CantSend {
    pub device_guid: String,
    pub input_label: String,
    pub mode: String,
    pub text: String,
}

/// `cant_send_line`: the card's red line, "" when every binding can be sent.
#[cfg(test)]
pub fn cant_send_line(count: i64) -> String {
    if count <= 0 {
        return String::new();
    }
    format!(
        "\u{26a0} {count} binding output{} not found",
        if count == 1 { "" } else { "s" }
    )
}

/// `cant_send_tip`: the first ten as "<input> (<mode>) -> <text>", then "... and n more".
pub fn cant_send_tip(items: &[CantSend]) -> String {
    let mut lines: Vec<String> = items
        .iter()
        .take(CANT_SEND_TIP_LIMIT)
        .map(|item| {
            format!(
                "{} ({}) \u{2192} {}",
                item.input_label, item.mode, item.text
            )
        })
        .collect();
    if items.len() > CANT_SEND_TIP_LIMIT {
        lines.push(format!(
            "\u{2026} and {} more",
            items.len() - CANT_SEND_TIP_LIMIT
        ));
    }
    lines.join("\n")
}

/// `apply_cant_send`: each card's count and tip from the profile's can't-send bindings, by
/// the binding's source device id. Returns the indexes of the cards that changed.
pub fn apply_cant_send(rows: &mut [Card], bindings: &[CantSend]) -> Vec<usize> {
    let mut groups: BTreeMap<String, Vec<CantSend>> = BTreeMap::new();
    for item in bindings {
        groups
            .entry(modules::guid_key(&item.device_guid))
            .or_default()
            .push(item.clone());
    }
    let mut changed = Vec::new();
    for (idx, row) in rows.iter_mut().enumerate() {
        let items: &[CantSend] = if row.direction == "source" {
            groups
                .get(&modules::guid_key(&row.guid))
                .map_or(&[][..], Vec::as_slice)
        } else {
            &[][..]
        };
        let count = items.len() as i64;
        let tip = cant_send_tip(items);
        if (count, &tip) != (row.cant_send_count, &row.cant_send_tip) {
            row.cant_send_count = count;
            row.cant_send_tip = tip;
            changed.push(idx);
        }
    }
    changed
}

/// What sends to one vJoy (03 S159): the bindings that send to it and the outputs they use
/// that its output module doesn't claim, each as a tooltip line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VJoyUse {
    pub vjoy_id: i64,
    /// How many bindings send to this vJoy.
    pub senders: usize,
    /// One line per used output the module doesn't claim ("Button 5 (sent by A, B)").
    pub unclaimed: Vec<String>,
}

/// `apply_vjoy_states` (03 S159, the vJoy counterpart of the source card's red line): a vJoy card
/// with an output module and used outputs it doesn't claim reads "unclaimed"; one with bindings
/// sending to it and no module reads "no-module"; one with neither reads "none-yet"; every
/// other card and a vJoy that is fine read "". Returns the indexes of the cards that changed.
pub fn apply_vjoy_states(rows: &mut [Card], uses: &[VJoyUse]) -> Vec<usize> {
    let mut changed = Vec::new();
    for (idx, row) in rows.iter_mut().enumerate() {
        let (state, count, tip) = if row.direction == "dest" && row.vjoy_id != 0 {
            let used = uses.iter().find(|u| u.vjoy_id == row.vjoy_id);
            let senders = used.map_or(0, |u| u.senders);
            if !row.is_module {
                if senders > 0 {
                    ("no-module", senders as i64, String::new())
                } else {
                    ("none-yet", 0, String::new())
                }
            } else if let Some(u) = used.filter(|u| !u.unclaimed.is_empty()) {
                (
                    "unclaimed",
                    u.unclaimed.len() as i64,
                    unclaimed_tip(&u.unclaimed),
                )
            } else {
                ("", 0, String::new())
            }
        } else {
            ("", 0, String::new())
        };
        if (state, count, &tip) != (row.vjoy_state.as_str(), row.vjoy_count, &row.vjoy_tip) {
            row.vjoy_state = state.to_string();
            row.vjoy_count = count;
            row.vjoy_tip = tip;
            changed.push(idx);
        }
    }
    changed
}

/// The first ten lines, then "... and n more" (as `cant_send_tip`).
pub fn unclaimed_tip(lines: &[String]) -> String {
    let mut out: Vec<String> = lines.iter().take(CANT_SEND_TIP_LIMIT).cloned().collect();
    if lines.len() > CANT_SEND_TIP_LIMIT {
        out.push(format!(
            "\u{2026} and {} more",
            lines.len() - CANT_SEND_TIP_LIMIT
        ));
    }
    out.join("\n")
}

/// Damaged, a vJoy another program holds (`in_use_elsewhere` is asked only
/// for a vJoy card), or what the card is.
pub fn card_status(row: &Card, in_use_elsewhere: &dyn Fn(i64) -> bool) -> String {
    if !row.damaged.is_empty() {
        return DAMAGED_STATUS.to_string();
    }
    if !row.connected {
        return NOT_CONNECTED_STATUS.to_string();
    }
    if row.direction == "dest" {
        if row.vjoy_id != 0 && in_use_elsewhere(row.vjoy_id) {
            return "In use by another program".to_string();
        }
        return "Virtual".to_string();
    }
    if row.is_module { "Connected" } else { "Stub" }.to_string()
}

/// A card with a module file shows its claimed counts.
pub fn set_claimed_counts(row: &mut Card, buttons: usize, axes: usize, hats: usize) {
    row.buttons = buttons as i64;
    row.axes = axes as i64;
    row.hats = hats as i64;
}
