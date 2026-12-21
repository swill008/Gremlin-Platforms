// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's `_build`, `_contents` and the first half of `_keep`.

use super::*;

// ---- the library's _build -----------------------------------------------------------

/// What `device_library._build` returns beside the bytes (`info`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Built {
    pub data: Vec<u8>,
    /// A damaged module file kept as it is: (entry, bytes).
    pub damaged: Option<(String, Vec<u8>)>,
    /// The module file kept exactly in `exact/`: (entry, bytes).
    pub exact: Option<(String, Vec<u8>)>,
}

/// `device_library._build`: the configuration of a device: the `.gmap` Export makes with
/// its wires in every mode of `wires` (None: no bindings). A stick with no module file
/// gets a `.gmap` of its bindings only. `keep_damaged` (autosaves): a damaged module file
/// goes in as it is, and the whole folder goes in under `exact/` (S18).
pub fn build_setup(
    env: &dyn GmapEnv,
    name: &str,
    guid: &str,
    wires: Option<&Value>,
    keep_damaged: bool,
) -> Result<Built, String> {
    let module = env.module_source(name, guid);
    let opts = GmapOptions {
        keep_damaged,
        no_file_ok: true,
        ..GmapOptions::default()
    };
    let members = gmap_members(env, name, guid, wires, &opts)?;
    let data = crate::stores::PackMembers { members }
        .write()
        .map_err(|e| e.to_string())?;
    let mut built = Built {
        data,
        ..Built::default()
    };
    let damaged = module.as_ref().is_some_and(|m| !m.damaged.is_empty());
    if let (true, Some(module)) = (damaged, &module) {
        built.damaged = Some((MODULE_JSON.to_owned(), module.bytes.clone()));
    }
    if keep_damaged && module.is_some() {
        let mut files = env.folder_files(name, guid)?;
        files.sort_by_key(|(path, _)| {
            path.split('/')
                .map(str::to_lowercase)
                .collect::<Vec<String>>()
        });
        let (data, exact) = with_folder(&built.data, &files)?;
        built.data = data;
        if !damaged {
            built.exact = exact;
        }
    }
    Ok(built)
}

// ---- _contents ----------------------------------------------------------------------

/// `device_library._contents`: what a pack holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contents {
    /// The parts it holds, in [`HOLDS`] order.
    pub holds: Vec<String>,
    pub modes: Vec<String>,
    /// Inputs with bindings (one per wire line).
    pub actions: i64,
    /// Inputs per vJoy.
    pub vjoys: Map<String, Value>,
}

/// `_contents(pack)` for a pack read by [`DevicePack::read`] (`_gmap_parts` gives the
/// module document, with a damaged file as `{}` and a "damaged" part).
pub fn contents(pack: &DevicePack) -> Contents {
    let doc = match (&pack.module, pack.gmap.get("damaged")) {
        (Some(m), damaged) if !truthy(damaged) => m.clone(),
        _ => json!({}),
    };
    let mut held: HashSet<&str> = HashSet::new();
    if truthy(doc.get("claim")) || truthy(doc.get("layout")) || !device_image_ref(&doc).is_empty() {
        held.insert("setup");
    }
    if truthy(doc.get("nodes")) || !device_photo_ref(&doc).is_empty() {
        held.insert("device_map");
    }
    if truthy(doc.get("view")) {
        held.insert("appearance");
    }
    if truthy(doc.get("calibration")) {
        held.insert("calibration");
    }
    // A damaged module file is a "damaged" object in the map (gmap.json's string
    // becomes {"file": "module.json", "reason": ...}).
    if truthy(pack.gmap.get("damaged")) {
        held.insert(DAMAGED_PART);
    }
    let mut modes = Vec::new();
    let mut actions = 0;
    let mut vjoys = Map::new();
    let wires = pack.wires.as_ref().and_then(Value::as_object);
    let blocks: Vec<String> = wires
        .and_then(|w| w.get("actions"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let library = action_library(&blocks);
    for mode in wires
        .and_then(|w| w.get("modes"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !mode.is_object() {
            continue;
        }
        modes.push(if truthy(mode.get("name")) {
            str_of(mode.get("name"))
        } else {
            "Default".to_owned()
        });
        let lines = mode.get("lines").and_then(Value::as_array);
        actions += lines.map_or(0, Vec::len) as i64;
        // Inputs per vJoy, from the actions each input block reaches.
        let inputs = mode.get("inputs").and_then(Value::as_array);
        for block in inputs.into_iter().flatten().filter_map(Value::as_str) {
            for vjoy in wire_vjoys(block, &library) {
                let key = vjoy.to_string();
                let n = vjoys.get(&key).and_then(Value::as_i64).unwrap_or(0) + 1;
                vjoys.insert(key, json!(n));
            }
        }
    }
    if !modes.is_empty() {
        held.insert("bindings");
    }
    Contents {
        holds: HOLDS
            .iter()
            .filter(|p| held.contains(*p))
            .map(|p| (*p).to_owned())
            .collect(),
        modes,
        actions,
        vjoys,
    }
}

// ---- _keep, first half ----------------------------------------------------------------

/// `_keep`'s keyword arguments the first half uses.
#[derive(Debug, Clone, Copy)]
pub struct KeepRequest<'a> {
    /// "user" or "autosave".
    pub origin: &'a str,
    pub own: bool,
    pub reason: &'a str,
    /// The parts to keep (None: all of [`PARTS`]).
    pub parts: Option<&'a [String]>,
    /// What the user called it, "" for no name; an autosave is called by its reason.
    pub name: &'a str,
    pub description: &'a str,
    pub keep_damaged: bool,
}

/// The first half of `device_library._keep`: one built and read-back `.gmap` per profile
/// (the module only when `profiles` is empty), as the drafts [`Library::keep_setups`]
/// writes. `device_name` is the device's own name (`Library::own_name`). Nothing has been
/// written when this returns, so an `Err` needs no clean-up.
///
/// [`Library::keep_setups`]: crate::library::Library::keep_setups
pub fn keep_drafts(
    env: &dyn GmapEnv,
    profiles: &dyn ProfilePort,
    device_name: &str,
    guid: &str,
    paths: &[String],
    req: &KeepRequest<'_>,
) -> Result<Vec<SetupDraft>, String> {
    if device_name.is_empty() {
        return Err("Choose a device.".into());
    }
    let wanted: Vec<String> = PARTS
        .iter()
        .filter(|p| req.parts.is_none_or(|w| w.iter().any(|x| x == *p)))
        .map(|p| (*p).to_owned())
        .collect();
    let sources: Vec<Option<&String>> = if paths.is_empty() {
        vec![None]
    } else {
        paths.iter().map(Some).collect()
    };
    let mut drafts = Vec::new();
    for source in sources {
        let mut wires: Option<Value> = None;
        if let Some(path) = source {
            let mut read = |model: &ProfileModel| {
                wires = Some(collect_wires(model, guid, None, env));
            };
            profiles.read(path, &mut read)?;
        }
        let built = build_setup(env, device_name, guid, wires.as_ref(), req.keep_damaged)?;
        let pack = read_back(&built.data)?;
        let found = contents(&pack);
        let holds: Vec<String> = found
            .holds
            .iter()
            .filter(|p| {
                wanted.contains(p)
                    || (p.as_str() == DAMAGED_PART && wanted.iter().any(|w| w == "setup"))
            })
            .cloned()
            .collect();
        let profile_name = match source {
            Some(path) if !path.is_empty() && path != "." => std::path::Path::new(path)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Open profile".to_owned()),
            Some(_) => "Open profile".to_owned(),
            None => String::new(),
        };
        let entry = built.damaged.as_ref().or(built.exact.as_ref());
        let profiles_json = match source {
            Some(path) => vec![json!({
                "name": profile_name,
                "path": if path.is_empty() { "." } else { path.as_str() },
                "modes": found.modes,
                "actions": found.actions,
            })],
            None => Vec::new(),
        };
        let autosave = req.origin == "autosave";
        drafts.push(SetupDraft {
            name: if autosave { req.reason } else { req.name }.to_owned(),
            description: req.description.to_owned(),
            made_by: String::new(),
            made: String::new(),
            origin: req.origin.to_owned(),
            own: req.own,
            reason: req.reason.to_owned(),
            holds,
            profiles: profiles_json,
            vjoys: found.vjoys,
            covers: autosave.then(|| wanted.clone()),
            module_file: if !autosave {
                String::new()
            } else if built.damaged.is_some() {
                "damaged".to_owned()
            } else {
                entry
                    .map(|(e, _)| e.rsplit('/').next().unwrap_or(e).to_owned())
                    .unwrap_or_default()
            },
            entry: entry.cloned(),
            pack: built.data,
        });
    }
    Ok(drafts)
}

/// `library.current_pack` after its device checks: the device's current settings as a pack
/// in memory (a damaged module file goes in as it is, S20a). `own_name` is the device's
/// own name, `profile` the profile whose bindings go in (None: none).
pub fn current_pack(
    env: &dyn GmapEnv,
    own_name: &str,
    guid: &str,
    profile: Option<&ProfileModel>,
) -> Result<CurrentPack, String> {
    let wires = profile.map(|p| collect_wires(p, guid, None, env));
    let built = build_setup(env, own_name, guid, wires.as_ref(), true)?;
    let pack = read_back(&built.data)?;
    let found = contents(&pack);
    Ok(CurrentPack {
        data: built.data,
        holds: found.holds,
        modes: found.modes,
    })
}
