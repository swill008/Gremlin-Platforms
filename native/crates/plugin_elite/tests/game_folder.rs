// SPDX-License-Identifier: GPL-3.0-only
//! Game folder detection (G3) and the settings functions, over fake machines and folders under
//! the test folder only. Every test fails on the old code because `game_folder` and the new
//! `settings` functions did not exist (the old code had a hard-coded C: list and `schemesFolder`).
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use elite_dangerous::game_folder::{self, EmptyMachine, Hive, Machine};
use elite_dangerous::settings::{self, Ctx, GameState};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

fn root(name: &str) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("elite-game-folder-tests")
        .join(name);
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A game folder with `Products\<product>\ControlSchemes`.
fn make_game(game: &Path, products: &[&str], with_schemes: &[&str]) {
    for p in products {
        fs::create_dir_all(game.join("Products").join(p)).unwrap();
    }
    for p in with_schemes {
        fs::create_dir_all(game.join("Products").join(p).join("ControlSchemes")).unwrap();
    }
}

#[derive(Default)]
struct Fake {
    registry: HashMap<(Hive, String, String), String>,
    env: HashMap<String, PathBuf>,
}

impl Fake {
    fn reg(mut self, hive: Hive, key: &str, value: &str, text: &str) -> Self {
        self.registry
            .insert((hive, key.into(), value.into()), text.into());
        self
    }
    fn env(mut self, name: &str, p: &Path) -> Self {
        self.env.insert(name.into(), p.to_path_buf());
        self
    }
}

impl Machine for Fake {
    fn registry_string(&self, hive: Hive, key: &str, value: &str) -> Option<String> {
        self.registry
            .get(&(hive, key.to_string(), value.to_string()))
            .cloned()
    }
    fn env(&self, name: &str) -> Option<PathBuf> {
        self.env.get(name).cloned()
    }
}

fn steam_fake(steam: &Path) -> Fake {
    Fake::default().reg(
        Hive::CurrentUser,
        game_folder::STEAM_USER_KEY,
        game_folder::STEAM_USER_VALUE,
        &steam.to_string_lossy().replace('\\', "/"),
    )
}

#[test]
fn libraryfolders_new_form_with_doubled_backslashes_and_repeats() {
    let text = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"359320"		"123456"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary\\"
		"contentid"		"5"
	}
	"2"
	{
		"path"		"D:\\SteamLibrary\\"
	}
}"#;
    let got = game_folder::parse_libraryfolders(text);
    assert_eq!(
        got,
        vec![
            PathBuf::from(r"C:\Program Files (x86)\Steam"),
            PathBuf::from(r"D:\SteamLibrary\"),
        ]
    );
}

#[test]
fn libraryfolders_old_form_and_garbage() {
    let old = "\"LibraryFolders\"\n{\n\t\"TimeNextStatsReport\"\t\t\"1\"\n\t\"ContentStatsID\"\t\t\"-5\"\n\t\"1\"\t\t\"D:\\\\SteamLibrary\"\n\t\"2\"\t\t\"E:\\\\Games\\\\Steam\"\n}";
    assert_eq!(
        game_folder::parse_libraryfolders(old),
        vec![
            PathBuf::from(r"D:\SteamLibrary"),
            PathBuf::from(r"E:\Games\Steam")
        ]
    );
    assert!(game_folder::parse_libraryfolders("{{ not a vdf \" \" \"").is_empty());
    assert!(game_folder::parse_libraryfolders("").is_empty());
}

#[test]
fn steam_game_in_the_second_library_is_found() {
    let base = root("steam-second");
    let steam = base.join("Steam");
    let lib2 = base.join("SteamLibrary");
    let lib2_text = lib2.to_string_lossy().replace('\\', "\\\\");
    write(
        &steam.join("steamapps").join("libraryfolders.vdf"),
        &format!(
            "\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{lib2_text}\"\n\t}}\n}}"
        ),
    );
    let game = lib2
        .join("steamapps")
        .join("common")
        .join("Elite Dangerous");
    make_game(
        &game,
        &["elite-dangerous-odyssey-64"],
        &["elite-dangerous-odyssey-64"],
    );
    let (found, from) = game_folder::find(&steam_fake(&steam)).expect("found");
    assert_eq!(found, game);
    assert_eq!(from, "Steam");
    assert_eq!(game_folder::schemes_dirs(&found).len(), 1);
}

#[test]
fn steam_path_falls_back_to_the_machine_key_and_the_acf_install_dir() {
    let base = root("steam-acf");
    let steam = base.join("Steam");
    fs::create_dir_all(&steam).unwrap();
    write(
        &steam.join("steamapps").join("appmanifest_359320.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"359320\"\n\t\"installdir\"\t\t\"Elite Odd Name\"\n}",
    );
    let game = steam
        .join("steamapps")
        .join("common")
        .join("Elite Odd Name");
    make_game(&game, &["p"], &["p"]);
    let fake = Fake::default().reg(
        Hive::LocalMachine,
        game_folder::STEAM_MACHINE_KEY,
        game_folder::STEAM_MACHINE_VALUE,
        &steam.to_string_lossy(),
    );
    assert_eq!(game_folder::find(&fake).unwrap().0, game);
}

#[test]
fn epic_manifest_install_location_is_found_and_bad_items_are_skipped() {
    let base = root("epic");
    let data = base.join("ProgramData");
    let manifests = data
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    let soundtrack = base.join("Epic Games").join("EliteSoundtrack");
    fs::create_dir_all(&soundtrack).unwrap();
    let game = base.join("Epic Games").join("EliteDangerous");
    make_game(
        &game,
        &["elite-dangerous-odyssey-64"],
        &["elite-dangerous-odyssey-64"],
    );
    let item = |loc: &Path| json!({"InstallLocation": loc.to_string_lossy()}).to_string();
    write(&manifests.join("a.item"), &item(&soundtrack));
    write(&manifests.join("b.item"), "{ this is damaged");
    write(&manifests.join("c.item"), &item(&game));
    write(&manifests.join("note.txt"), "ignored");
    let fake = Fake::default().env("ProgramData", &data);
    assert_eq!(
        game_folder::epic_install_locations(&manifests),
        vec![soundtrack, game.clone()]
    );
    let (found, from) = game_folder::find(&fake).expect("found");
    assert_eq!((found, from), (game, "Epic"));
}

#[test]
fn frontier_uninstall_key_and_products_folder_are_found() {
    let base = root("frontier");
    let launcher = base.join("Frontier").join("EDLaunch");
    make_game(
        &launcher,
        &["elite-dangerous-odyssey-64"],
        &["elite-dangerous-odyssey-64"],
    );
    let fake = Fake::default().reg(
        Hive::LocalMachine,
        game_folder::FRONTIER_UNINSTALL_KEY,
        game_folder::FRONTIER_UNINSTALL_VALUE,
        &launcher.to_string_lossy(),
    );
    assert_eq!(
        game_folder::find(&fake).unwrap(),
        (launcher, "Frontier launcher")
    );

    let local = base.join("Local");
    let products = local.join("Frontier_Developments");
    make_game(
        &products,
        &["elite-dangerous-odyssey-64"],
        &["elite-dangerous-odyssey-64"],
    );
    let fake = Fake::default().env("LOCALAPPDATA", &local);
    assert_eq!(
        game_folder::find(&fake).unwrap(),
        (products, "Frontier products")
    );
}

#[test]
fn products_without_control_schemes_do_not_count_and_every_product_is_searched() {
    let base = root("products");
    let none = base.join("none");
    make_game(&none, &["a", "b"], &[]);
    assert!(game_folder::schemes_dirs(&none).is_empty());
    let second = base.join("second");
    make_game(&second, &["a", "b"], &["b"]);
    assert_eq!(
        game_folder::schemes_dirs(&second),
        vec![second.join("Products").join("b").join("ControlSchemes")]
    );
    // the folder may be given as Products, as one product, or as ControlSchemes itself
    let schemes = second.join("Products").join("b").join("ControlSchemes");
    assert_eq!(
        game_folder::schemes_dirs(&second.join("Products")),
        vec![schemes.clone()]
    );
    assert_eq!(
        game_folder::schemes_dirs(&second.join("Products").join("b")),
        vec![schemes.clone()]
    );
    assert_eq!(game_folder::schemes_dirs(&schemes), vec![schemes]);
    // a candidate without ControlSchemes is skipped for the next one
    let steam = base.join("Steam");
    make_game(
        &steam
            .join("steamapps")
            .join("common")
            .join("Elite Dangerous"),
        &["a"],
        &[],
    );
    let launcher = base.join("Frontier").join("EDLaunch");
    make_game(&launcher, &["a"], &["a"]);
    let fake = steam_fake(&steam).env("ProgramFiles(x86)", &base);
    assert_eq!(
        game_folder::find(&fake).unwrap(),
        (launcher, "Frontier launcher")
    );
}

fn ctx<'a>(data: &'a Path, test_mode: bool, test_dir: Option<&'a Path>) -> Ctx<'a> {
    Ctx {
        data,
        test_mode,
        test_dir,
    }
}

#[test]
fn set_settings_game_folder_rules_and_reply() {
    let base = root("settings");
    let data = base.join("data");
    fs::create_dir_all(&data).unwrap();
    let outside = root("settings-outside");
    make_game(&outside, &["p"], &["p"]);
    let game = base.join("Game");
    make_game(&game, &["p"], &["p"]);
    let empty = base.join("Empty");
    fs::create_dir_all(&empty).unwrap();
    let c = ctx(&data, true, Some(&base));

    let code = |args| settings::apply_settings(&c, &args).unwrap_err().code;
    assert_eq!(
        code(json!({"gameFolder": base.join("nope").to_string_lossy()})),
        "not_found"
    );
    assert_eq!(
        code(json!({"gameFolder": outside.to_string_lossy()})),
        "refused"
    );
    assert_eq!(
        code(json!({"gameFolder": empty.to_string_lossy()})),
        "not_a_game_folder"
    );

    settings::apply_settings(&c, &json!({"gameFolder": game.to_string_lossy()})).unwrap();
    let reply = settings::settings_reply(&c, &EmptyMachine);
    assert_eq!(reply["gameFolder"], json!(game.to_string_lossy()));
    assert_eq!(reply["gameFound"], json!(true));
    settings::apply_settings(&c, &json!({"gameFolder": ""})).unwrap();
    let reply = settings::settings_reply(&c, &EmptyMachine);
    assert_eq!(reply["gameFolder"], json!(""));
    assert_eq!(reply["gameFound"], json!(false));
}

#[test]
fn typed_game_folder_wins_over_detection_and_empty_shows_the_detected_one() {
    let base = root("typed-wins");
    let data = base.join("data");
    fs::create_dir_all(&data).unwrap();
    let steam = base.join("Steam");
    let detected = steam
        .join("steamapps")
        .join("common")
        .join("Elite Dangerous");
    make_game(&detected, &["p"], &["p"]);
    let typed = base.join("Mine");
    make_game(&typed, &["q"], &["q"]);
    let fake = steam_fake(&steam);
    let c = ctx(&data, false, None);

    let reply = settings::settings_reply(&c, &fake);
    // Compared as paths: the detected folder comes back with Windows separators.
    assert_eq!(
        Path::new(reply["detectedGame"].as_str().unwrap()),
        detected.as_path()
    );
    assert_eq!(reply["detectedFrom"], json!("Steam"));
    assert_eq!(reply["gameFolder"], json!(""));
    assert!(matches!(
        settings::game_state(&c, &fake),
        GameState::Detected { .. }
    ));

    settings::apply_settings(&c, &json!({"gameFolder": typed.to_string_lossy()})).unwrap();
    assert_eq!(
        settings::game_schemes_dirs(&c, &fake),
        vec![typed.join("Products").join("q").join("ControlSchemes")]
    );
    // the detected folder is still reported for the greyed text
    let reply = settings::settings_reply(&c, &fake);
    assert_eq!(
        Path::new(reply["detectedGame"].as_str().unwrap()),
        detected.as_path()
    );
    assert_eq!(reply["gameFolder"], json!(typed.to_string_lossy()));
}

#[test]
fn test_mode_never_reads_the_machine() {
    let base = root("test-mode");
    let data = base.join("data");
    fs::create_dir_all(&data).unwrap();
    let steam = base.join("Steam");
    make_game(
        &steam
            .join("steamapps")
            .join("common")
            .join("Elite Dangerous"),
        &["p"],
        &["p"],
    );
    let fake = steam_fake(&steam);
    let c = ctx(&data, true, Some(&base));
    let reply = settings::settings_reply(&c, &fake);
    assert_eq!(reply["detectedGame"], json!(""));
    assert_eq!(reply["gameFound"], json!(false));
    assert!(settings::game_schemes_dirs(&c, &fake).is_empty());
    assert_eq!(game_folder::machine(true).env("LOCALAPPDATA"), None);
}

#[test]
fn missing_preset_errors_name_the_real_cause() {
    let base = root("missing");
    let data = base.join("data");
    fs::create_dir_all(&data).unwrap();
    let c = ctx(&data, false, None);
    let err = |m: &dyn Machine| {
        settings::missing_preset_error("KeyboardMouseOnly", "On Foot", &c, m).code
    };
    assert_eq!(err(&Fake::default()), "game_not_found");

    let steam = base.join("Steam");
    make_game(
        &steam
            .join("steamapps")
            .join("common")
            .join("Elite Dangerous"),
        &["p"],
        &["p"],
    );
    assert_eq!(err(&steam_fake(&steam)), "preset_missing_in_game");

    let gone = base.join("Gone");
    make_game(&gone, &["p"], &["p"]);
    settings::apply_settings(&c, &json!({"gameFolder": gone.to_string_lossy()})).unwrap();
    fs::remove_dir_all(gone.join("Products")).unwrap();
    assert_eq!(err(&Fake::default()), "game_folder_invalid");
}

#[test]
fn bindings_check_codes_and_found_follow_the_result() {
    let base = root("bindings");
    let data = base.join("data");
    fs::create_dir_all(&data).unwrap();
    assert_eq!(
        settings::bindings_check(None).unwrap_err().code,
        "no_folder"
    );
    assert_eq!(
        settings::bindings_check(Some(&base.join("missing")))
            .unwrap_err()
            .code,
        "bindings_folder_missing"
    );
    let folder = base.join("Bindings");
    fs::create_dir_all(&folder).unwrap();
    assert_eq!(
        settings::bindings_check(Some(&folder)).unwrap_err().code,
        "no_start_preset"
    );

    let c = ctx(&data, true, Some(&base));
    settings::apply_settings(&c, &json!({"bindingsFolder": folder.to_string_lossy()})).unwrap();
    let reply = settings::settings_reply(&c, &EmptyMachine);
    assert_eq!(reply["found"], json!(true));
    assert_eq!(reply["bindingsFound"], json!(false));
    assert!(reply["bindingsProblem"]
        .as_str()
        .unwrap()
        .contains("StartPreset.4.start"));

    write(
        &folder.join("StartPreset.4.start"),
        "Custom\nCustom\nCustom\nCustom",
    );
    let reply = settings::settings_reply(&c, &EmptyMachine);
    assert_eq!(reply["bindingsFound"], json!(true));
    assert_eq!(reply["bindingsProblem"], json!(""));
}
