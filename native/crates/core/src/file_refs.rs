// SPDX-License-Identifier: GPL-3.0-only

//! How an action names a file (D-SHARE-DEVICES; 03 S152, 05 S183-S184, 08 S136-S138). The one owner
//! of three forms, each in the path text itself, so saving, Undo and copying keep them. None is
//! a real path: Windows allows no `<` in a file name.
//!
//! - `<device 03357ca0-...>\sounds\beep.wav`: a sound kept in that device's own folder. In a
//!   device file the id is left out: `<device>\sounds\beep.wav`.
//! - `<user>\tools\hello.exe`, `<profiles>\flying.xml`: a path on somebody else's PC, with
//!   nothing of that person in it.
//! - `<unlinked>` before a program or profile that came in a device file: it does nothing until
//!   the user links it to a file on this PC.

/// The folder of a device's own sounds, in its device folder.
pub const SOUNDS: &str = "sounds";

const UNLINKED: &str = "<unlinked>";
const USER: &str = "<user>";
const PROFILES: &str = "<profiles>";

/// The folders whose names give the user away.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    user: String,
    profiles: String,
}

impl Places {
    /// `user`: `%USERPROFILE%`; `profiles`: the profiles folder.
    pub fn new(user: &str, profiles: &str) -> Places {
        let plain = |t: &str| {
            t.trim()
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_owned()
        };
        Places {
            user: plain(user),
            profiles: plain(profiles),
        }
    }

    /// The user's name, as the last folder of their user folder.
    fn name(&self) -> &str {
        self.user.rsplit('\\').next().unwrap_or_default()
    }

    /// A path, or a program's arguments, with nothing of the user in it.
    pub fn hide(&self, text: &str) -> String {
        let text = replace_folder(text, &self.profiles, PROFILES);
        let text = replace_folder(&text, &self.user, USER);
        replace_name(&text, self.name())
    }

    /// The text of a file that can't be read as JSON (a damaged module file), where every `\\` of
    /// a path is written twice.
    pub fn hide_raw(&self, text: &str) -> String {
        let twice = Places {
            user: self.user.replace('\\', r"\\"),
            profiles: self.profiles.replace('\\', r"\\"),
        };
        self.hide(&twice.hide(text))
    }

    /// Where a hidden path would be on this PC: what the file chooser of Link… opens at.
    pub fn show(&self, path: &str) -> String {
        let path = path.strip_prefix(UNLINKED).unwrap_or(path);
        let path = match (path.strip_prefix(PROFILES), path.strip_prefix(USER)) {
            (Some(rest), _) => format!("{}{rest}", self.profiles),
            (_, Some(rest)) => format!("{}{rest}", self.user),
            _ => path.to_owned(),
        };
        path.replace(USER, self.name())
    }
}

fn same(text: &str, at: usize, part: &str) -> bool {
    text.get(at..at + part.len())
        .is_some_and(|t| t.replace('/', "\\").to_lowercase() == part.to_lowercase())
}

fn is_end(text: &str, at: usize) -> bool {
    text[at..]
        .chars()
        .next()
        .is_none_or(|c| matches!(c, '\\' | '/' | '"' | '\'' | ' ' | ';' | ','))
}

/// Every `folder` in the text, as a whole folder name, becomes `mark`.
fn replace_folder(text: &str, folder: &str, mark: &str) -> String {
    if folder.is_empty() {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut at = 0;
    while at < text.len() {
        if same(text, at, folder) && is_end(text, at + folder.len()) {
            out.push_str(mark);
            at += folder.len();
        } else {
            let c = text[at..].chars().next().unwrap_or_default();
            out.push(c);
            at += c.len_utf8().max(1);
        }
    }
    out
}

/// Every folder called `name` in the text becomes `<user>`.
fn replace_name(text: &str, name: &str) -> String {
    if name.is_empty() {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut at = 0;
    let mut after_slash = false;
    while at < text.len() {
        if after_slash && same(text, at, name) && is_end(text, at + name.len()) {
            out.push_str(USER);
            at += name.len();
            after_slash = false;
            continue;
        }
        let c = text[at..].chars().next().unwrap_or_default();
        after_slash = matches!(c, '\\' | '/');
        out.push(c);
        at += c.len_utf8().max(1);
    }
    out
}

/// Whether this program or profile waits to be linked. A hidden path counts too, whatever the
/// file it came from says.
pub fn is_unlinked(path: &str) -> bool {
    [UNLINKED, USER, PROFILES].iter().any(|m| path.contains(m))
}

/// The path, waiting to be linked ("" stays "").
pub fn unlink(path: &str) -> String {
    if path.trim().is_empty() || path.starts_with(UNLINKED) {
        return path.to_owned();
    }
    format!("{UNLINKED}{path}")
}

/// The path as windows show it: without the mark, and a kept sound by its file name.
pub fn shown(path: &str) -> String {
    match kept(path) {
        Some(sound) => sound.file,
        None => path.strip_prefix(UNLINKED).unwrap_or(path).to_owned(),
    }
}

/// A sound kept in a device's own folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The device's id, lower case with dashes; "" in a device file: the device it is for.
    pub device: String,
    /// The plain file name.
    pub file: String,
}

impl Kept {
    /// The path text an action holds.
    pub fn path(&self) -> String {
        let id = self.device.trim().trim_matches(['{', '}']).to_lowercase();
        let space = if id.is_empty() { "" } else { " " };
        format!("<device{space}{id}>\\{SOUNDS}\\{}", self.file)
    }
}

/// The kept sound a path names; None for any other path, and for a name that would leave the
/// folder.
pub fn kept(path: &str) -> Option<Kept> {
    let (device, rest) = path.strip_prefix("<device")?.split_once('>')?;
    let file = rest.replace('/', "\\");
    let file = file
        .strip_prefix('\\')?
        .strip_prefix(SOUNDS)?
        .strip_prefix('\\')?;
    if file.trim().is_empty() || file == ".." || file.contains(['\\', ':', '<', '>']) {
        return None;
    }
    Some(Kept {
        device: device.trim().to_lowercase(),
        file: file.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places::new(r"C:\Users\Sam", r"C:\Users\Sam\Gremlin Platforms\profiles\")
    }

    #[test]
    fn nothing_of_the_user_stays_in_a_path() {
        let p = places();
        for (path, want) in [
            (r"C:\Users\Sam\tools\hello.exe", r"<user>\tools\hello.exe"),
            (r"c:/users/sam/tools/hello.exe", r"<user>/tools/hello.exe"),
            (r"E:\Users\Sam\Tools\x.exe", r"E:\Users\<user>\Tools\x.exe"),
            (
                r"C:\Users\Sam\Gremlin Platforms\profiles\fly.xml",
                r"<profiles>\fly.xml",
            ),
            (r"D:\Tools\x.exe", r"D:\Tools\x.exe"),
            (r"C:\Users\Samantha\x.exe", r"C:\Users\Samantha\x.exe"),
            (
                r#"--log "C:\Users\Sam\a b\log.txt" --user x"#,
                r#"--log "<user>\a b\log.txt" --user x"#,
            ),
            (r"C:\Users\Sam", "<user>"),
            ("é\\Sam\\ü", "é\\<user>\\ü"),
        ] {
            assert_eq!(p.hide(path), want);
            assert_eq!(p.hide(want), want, "a second time changes nothing");
        }
        assert_eq!(Places::default().hide(r"C:\x"), r"C:\x");
        assert_eq!(
            p.hide_raw(r#"{"src": "C:\\Users\\Sam\\a.png", "b": "E:\\Sam\\c", "#),
            r#"{"src": "<user>\\a.png", "b": "E:\\<user>\\c", "#
        );
    }

    #[test]
    fn link_opens_where_the_file_would_be_here() {
        let here = Places::new(r"D:\People\Kim", r"D:\GP\profiles");
        assert_eq!(
            here.show(r"<unlinked><user>\tools\a.exe"),
            r"D:\People\Kim\tools\a.exe"
        );
        assert_eq!(here.show(r"<profiles>\fly.xml"), r"D:\GP\profiles\fly.xml");
        assert_eq!(here.show(r"E:\Users\<user>\a.exe"), r"E:\Users\Kim\a.exe");
        assert_eq!(here.show(r"D:\a.exe"), r"D:\a.exe");
    }

    #[test]
    fn a_path_from_a_device_file_waits_to_be_linked() {
        let path = unlink(r"D:\Tools\x.exe");
        assert!(is_unlinked(&path));
        assert_eq!(unlink(&path), path);
        assert_eq!(shown(&path), r"D:\Tools\x.exe");
        assert!(
            is_unlinked(r"<user>\x.exe"),
            "also when the mark is missing"
        );
        assert!(!is_unlinked(r"D:\Tools\x.exe"));
        assert_eq!(unlink(""), "");
    }

    #[test]
    fn a_kept_sound_names_its_device_and_never_leaves_the_folder() {
        let sound = Kept {
            device: "{03357CA0-A6E3-11F1-8001-444553540000}".into(),
            file: "beep.wav".into(),
        };
        let path = sound.path();
        assert_eq!(
            path,
            r"<device 03357ca0-a6e3-11f1-8001-444553540000>\sounds\beep.wav"
        );
        assert_eq!(
            kept(&path).unwrap().device,
            "03357ca0-a6e3-11f1-8001-444553540000"
        );
        assert_eq!(shown(&path), "beep.wav");
        let in_file = Kept {
            device: String::new(),
            file: "beep.wav".into(),
        }
        .path();
        assert_eq!(in_file, r"<device>\sounds\beep.wav");
        assert_eq!(kept(&in_file).unwrap().device, "");
        for bad in [
            r"<device>\sounds\..\x.wav",
            r"<device>\sounds\..",
            r"<device>\sounds\",
            r"<device>\sounds\C:x.wav",
            r"C:\sounds\x.wav",
        ] {
            assert_eq!(kept(bad), None, "{bad}");
        }
    }
}
