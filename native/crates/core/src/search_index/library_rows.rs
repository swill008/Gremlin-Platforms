// SPDX-License-Identifier: GPL-3.0-only

//! Rows from the Device Library's configurations (`.gmap` files).

use super::*;

// ---- the Device Library's configurations ------------------------------------------------

/// Python `uuid.uuid5(uuid.NAMESPACE_URL, name)`.
fn uuid5_url(name: &str) -> String {
    const NAMESPACE_URL: [u8; 16] = [
        0x6b, 0xa7, 0xb8, 0x11, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30,
        0xc8,
    ];
    let mut hasher = Sha1::new();
    hasher.update(NAMESPACE_URL);
    hasher.update(name.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    normalize_uuid(&hex::encode(bytes))
}

/// `_setup_uid`: a configuration's device id, or one made from its name.
pub fn setup_uid(guid: &str, name: &str) -> String {
    // `uuid.UUID(text)`: braces, "urn:" / "uuid:" and hyphens are dropped.
    let text = guid.trim().trim_matches(['{', '}']);
    let text = text.replace("urn:", "").replace("uuid:", "");
    let hex: String = text.trim_matches(['{', '}']).replace('-', "");
    if hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        normalize_uuid(&hex)
    } else {
        uuid5_url(&format!("gremlin-device:{name}"))
    }
}

/// `_setup_profile`: a configuration's wires as a profile that is never opened, filled
/// through the Library's own path (`add_inputs`, as a Device Pack import does).
pub fn setup_profile(wires: &Value, uid: &str) -> Result<ProfileModel, String> {
    let text = |block: &Value| match block {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let actions: Vec<String> = wires
        .get("actions")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(text).collect())
        .unwrap_or_default();
    let inputs: Vec<String> = wires
        .get("modes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .flat_map(|mode| {
            mode.get("inputs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .map(text)
        .collect();
    let mut made = ProfileModel::new();
    made.add_inputs(uid, &inputs, &actions, false)
        .map_err(|e| e.to_string())?;
    Ok(made)
}

/// `device_library.setup_wires`: a configuration's wires (`{}` when it holds none), or why
/// they can't be read, in Python's words.
fn setup_wires(library: &Library, key: &str) -> Result<Value, String> {
    let bytes = match library.pack_read(key) {
        None => return Err("The configuration is gone.".to_owned()),
        Some(Err(strerror)) => {
            // `zipfile.ZipFile(path)` raised: `str(OSError)` names the file.
            let path = library.pack_path(key).unwrap_or_default();
            return Err(match fs::read(&path) {
                Err(e) => missing_pack_text(&e, &path),
                Ok(_) => format!("It couldn't be read ({strerror})."),
            });
        }
        Some(Ok(bytes)) => bytes,
    };
    pack_wires(&bytes)
}

/// `_read_pack`'s reason for a pack file that can't be opened.
pub(super) fn missing_pack_text(e: &std::io::Error, path: &str) -> String {
    format!(
        "It couldn't be read ({}).",
        os_error_text(e, path, OsStyle::Errno)
    )
}

/// `device_library._read_pack(data)["wires"]` (`{}` when it holds none), or why the pack
/// can't be read, in Python's words and order: the zip, its size, gmap.json, the parts
/// `_gmap_parts` reads (module.json, wires.json, the outputs), then `testzip`.
pub fn pack_wires(data: &[u8]) -> Result<Value, String> {
    use std::io::Read;
    let cant = |why: &str| format!("It couldn't be read ({why}).");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))
        .map_err(|_| cant("File is not a zip file"))?;
    if zip.len() > crate::stores::PACK_MAX_ENTRIES {
        return Err("This file has too many parts to read.".to_owned());
    }
    let mut names = Vec::with_capacity(zip.len());
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let file = zip.by_index_raw(i).map_err(|e| cant(&e.to_string()))?;
        total = total.saturating_add(file.size());
        let name = file.name().map_err(|e| cant(&e.to_string()))?;
        names.push(name.into_owned());
    }
    if total > PACK_MAX_UNPACKED {
        let mb = 1024 * 1024;
        return Err(format!(
            "This file is too big to read: it unpacks to {} MB and the most is {} MB.",
            total / mb,
            PACK_MAX_UNPACKED / mb
        ));
    }
    if !names.iter().any(|n| n == GMAP_JSON) {
        return Err("It has no gmap.json.".to_owned());
    }
    // `zf.read(name)`: the last member of that name, its CRC checked.
    let mut read = |index: usize, name: &str| -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut file = zip
            .by_index(index)
            .map_err(|_| cant(&format!("Bad CRC-32 for file {}", str_repr(name))))?;
        // A member may be bigger than its header says: read no more than the limit.
        let read = (&mut file)
            .take(PACK_MAX_UNPACKED + 1)
            .read_to_end(&mut bytes);
        if bytes.len() as u64 > PACK_MAX_UNPACKED {
            return Err("This file is too big to read.".to_owned());
        }
        read.map_err(|e| {
            // A stream cut short inside its declared sizes reads to a bad CRC in Python.
            if e.kind() == std::io::ErrorKind::UnexpectedEof
                || e.to_string().contains("Invalid checksum")
            {
                cant(&format!("Bad CRC-32 for file {}", str_repr(name)))
            } else {
                // Python's zlib.error out of the deflate stream: a damaged member.
                "It is damaged.".to_owned()
            }
        })?;
        Ok(bytes)
    };
    let mut json_part = |name: &str| -> Result<Value, String> {
        let index = names.iter().rposition(|n| n == name).unwrap_or_default();
        let bytes = read(index, name)?;
        let text = match std::str::from_utf8(&bytes) {
            Ok(text) => text,
            Err(_) => {
                let why = utf8_error_text(&bytes).unwrap_or_default();
                return Err(cant(&format!("its {name}: {why}")));
            }
        };
        pyjson::parse(text).map_err(|why| cant(&format!("its {name}: {why}")))
    };
    let head = json_part(GMAP_JSON)?;
    if !head.is_object() {
        return Err("Its gmap.json isn't a document.".to_owned());
    }
    if names.iter().any(|n| n == GMAP_MODULE) && !truthy(head.get("damaged")) {
        let doc = json_part(GMAP_MODULE)?;
        if !doc.is_object() {
            return Err("Its module.json isn't a document.".to_owned());
        }
    }
    let mut wires = json!({});
    if names.iter().any(|n| n == GMAP_WIRES) {
        wires = json_part(GMAP_WIRES)?;
        let problem = wires_problem(&wires);
        if !problem.is_empty() {
            return Err(problem);
        }
    }
    for name in names.clone() {
        if name.starts_with(GMAP_OUTPUTS)
            && name.to_lowercase().ends_with(".json")
            && !json_part(&name)?.is_object()
        {
            return Err(format!("Its {name} isn't a JSON object."));
        }
    }
    // `testzip`: every member read through, the first bad CRC makes it damaged.
    for i in 0..zip.len() {
        let mut sink = Vec::new();
        let good = zip
            .by_index(i)
            .is_ok_and(|mut file| file.read_to_end(&mut sink).is_ok());
        if !good {
            return Err("It is damaged.".to_owned());
        }
    }
    Ok(if wires.is_object() { wires } else { json!({}) })
}

/// `library_rows`: every Device Library configuration that holds bindings, as rows.
pub fn library_rows(library: &Library, facts: &dyn UsageFacts) -> Result<Vec<SearchRow>, String> {
    let mut rows = Vec::new();
    for device in library.devices() {
        for setup in &device.setups {
            if !setup.holds.iter().any(|h| h == "bindings") {
                continue;
            }
            let wires = match setup_wires(library, &setup.key) {
                Ok(wires) => wires,
                Err(why) => {
                    log::info!(target: "system", "Search: configuration {}: {why}", setup.name);
                    continue;
                }
            };
            let made = setup_profile(&wires, &setup_uid(&device.guid, &device.name))?;
            let name = if setup.name.is_empty() {
                &device.name
            } else {
                &setup.name
            };
            let stamp = library
                .pack_path(&setup.key)
                .and_then(|path| stamp_ms_of(Path::new(&path)));
            rows.extend(stamped(
                profile_rows(
                    made.document(),
                    facts,
                    "library",
                    name,
                    &setup.pack,
                    &device.name,
                ),
                stamp,
            ));
        }
    }
    Ok(rows)
}

/// The Device Library as a source ([`SearchIndex::register_source`] "Device Library").
pub fn library_source(library: Arc<Library>, facts: Arc<dyn IndexFacts>) -> Lister {
    Arc::new(move || library_rows(&library, &*facts))
}
