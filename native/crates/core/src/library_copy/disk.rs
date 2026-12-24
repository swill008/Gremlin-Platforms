// SPDX-License-Identifier: GPL-3.0-only

//! [`DiskProfiles`]: the file-only [`ProfilePort`] (saved profiles, no open one).

use super::*;

/// A [`ProfilePort`] over saved files only (no open profile): what a headless run or a
/// test uses. `Batch._apply_saved`: read, change, and save only when the text changed.
#[derive(Default)]
pub struct DiskProfiles {
    pub ctx: LoadContext,
}

fn file_name_of(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}

impl DiskProfiles {
    pub(super) fn load(&self, path: &str) -> Result<ProfileModel, String> {
        let name = file_name_of(path);
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(_) => return Err(format!("{name}: the file isn't there.")),
        };
        // The one decoder (04, new encoding statement).
        let decoded = crate::file_text::decode(&bytes)
            .map_err(|refused| format!("{name} couldn't be read: {refused}"))?;
        let mut model = ProfileModel::load(&decoded.text, Some(PathBuf::from(path)), &self.ctx)
            .map_err(|e| format!("{name} couldn't be read: {e}"))?;
        if decoded.replaced {
            model.note_characters_replaced();
        }
        Ok(model)
    }
}

impl ProfilePort for DiskProfiles {
    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
        let model = self.load(path)?;
        f(&model);
        Ok(())
    }

    fn batch(&self, paths: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
        let mut result = BatchResult {
            ok: true,
            ..BatchResult::default()
        };
        let mut seen: Vec<String> = Vec::new();
        let mut problems: Vec<String> = Vec::new();
        for path in paths {
            let key = path.to_lowercase();
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let name = file_name_of(path);
            let problem = (|| -> Result<(), String> {
                let mut model = self
                    .load(path)
                    .map_err(|e| format!("{e} It was left as it was."))?;
                let answer = change(&mut model, false);
                if answer.failed {
                    let why = if answer.error.is_empty() {
                        "it couldn't be changed".to_owned()
                    } else {
                        answer.error
                    };
                    return Err(format!("{name} wasn't changed: {why}"));
                }
                if Some(model.xml_text().as_str()) == model.saved_snapshot() {
                    result.notes.extend(answer.notes);
                    result.warnings.extend(answer.warnings);
                    return Ok(());
                }
                if model.characters_replaced() {
                    // Nothing lost silently: the file keeps what this read couldn't.
                    return Err(crate::file_text::kept_as_it_was(&name));
                }
                model
                    .save(
                        std::path::Path::new(path),
                        |_| None,
                        // The one shared save (01 S242), on the program clock.
                        |p, bytes| {
                            let clock = crate::clock::program();
                            crate::module_file_io::write_bytes(p, bytes, clock.as_ref()).map_err(
                                |e| crate::GremlinError::Io {
                                    context: p.display().to_string(),
                                    source: e.error,
                                },
                            )
                        },
                    )
                    .map_err(|e| {
                        format!("{name} couldn't be saved ({e}); it was left as it was.")
                    })?;
                result.notes.extend(answer.notes);
                result.warnings.extend(answer.warnings);
                result.changed.push(path.clone());
                Ok(())
            })();
            if let Err(problem) = problem {
                problems.push(problem.clone());
                result.failed_in(path, problem);
            }
        }
        result.finish(label, &problems);
        result
    }

    fn exists(&self, stored: &str) -> bool {
        !stored.trim().is_empty() && stored != "." && std::path::Path::new(stored).is_file()
    }
}
