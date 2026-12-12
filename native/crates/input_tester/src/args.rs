// SPDX-License-Identifier: GPL-3.0-only

//! The command line: `gremlin_input_tester [--gremlin-dir "<user>\Gremlin Platforms"]`
//! (Python `input_tester.py`, `argparse` with `parse_known_args`: anything else is ignored).

/// `--gremlin-dir`'s value: `--gremlin-dir X` or `--gremlin-dir=X`; the last one wins.
pub fn gremlin_dir(args: &[String]) -> Option<String> {
    let mut found = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if let Some(value) = arg.strip_prefix("--gremlin-dir=") {
            found = Some(value.to_owned());
        } else if arg == "--gremlin-dir" {
            if let Some(value) = iter.next() {
                found = Some(value.clone());
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn reads_both_forms_and_ignores_the_rest() {
        assert_eq!(gremlin_dir(&v(&[])), None);
        assert_eq!(gremlin_dir(&v(&["--other"])), None);
        assert_eq!(
            gremlin_dir(&v(&["--gremlin-dir", "C:/g", "x"])),
            Some("C:/g".to_owned())
        );
        assert_eq!(
            gremlin_dir(&v(&["--gremlin-dir=C:/g"])),
            Some("C:/g".to_owned())
        );
        assert_eq!(
            gremlin_dir(&v(&["--gremlin-dir", "a", "--gremlin-dir=b"])),
            Some("b".to_owned())
        );
        assert_eq!(gremlin_dir(&v(&["--gremlin-dir"])), None);
    }
}
