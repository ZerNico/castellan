//! What the training generator needs.

use std::collections::{BTreeMap, BTreeSet};

use crate::tables::Row;
use crate::{Clips, Game, Part, Pose, Rect, Result, Selection, Set};

/// Characters that aren't in the table of troops.
const CHARACTERS: [&str; 6] = [
    "chr_worker",
    "hero_aq_default",
    "hero_bk_default",
    "hero_gw_default",
    "hero_mp_default",
    "hero_rc_default",
];

/// Those of the Builder Base.
const BUILDER_CHARACTERS: [&str; 14] = [
    "chr_archer2",
    "chr_b_skeleton",
    "chr_barbarian2",
    "chr_bat",
    "chr_beta_minion",
    "chr_cannon_mortar_cart",
    "chr_drop_ship",
    "chr_electro_fire_wizard",
    "chr_giant2",
    "chr_hog_glider",
    "chr_night_witch",
    "chr_skeleton",
    "chr_super_pekka",
    "chr_zappies",
];

/// What the game draws over buildings.
pub(crate) const OVERLAYS: [&str; 21] = [
    "building_clan_games_task",
    "building_clock_tower_boost_now",
    "building_generic_claim",
    "building_generic_notification",
    "building_progress_bar",
    "building_resources_dark_elixir",
    "building_resources_dark_elixir_full",
    "building_resources_elixir",
    "building_resources_elixir2",
    "building_resources_elixir2_full",
    "building_resources_elixir_full",
    "building_resources_gem",
    "building_resources_gem_full",
    "building_resources_gold",
    "building_resources_gold2",
    "building_resources_gold2_full",
    "building_resources_gold_full",
    "building_resources_villager_ready",
    "building_text_print",
    "building_upgrade_available",
    "building_upgrading_clip",
];

/// Over units once they're hurt: the attacker's, the defender's, those from
/// the Clan Castle and the heroes'. Their timeline fills them.
const HEALTH_BARS: [&str; 6] = [
    "health_bar",
    "health_bar_clan",
    "health_bar_defender",
    "health_bar_enemy",
    "hero_health_bar",
    "hero_health_bar_enemy",
];

/// Spells and what units do, drawn over a battle.
const EFFECTS: [&str; 2] = ["vfx_character", "vfx_spells"];

/// Plenty for every sprite.
const SPRITE_AREA: Rect = Rect {
    x0: -2000,
    y0: -2000,
    x1: 2000,
    y1: 2000,
};
/// The village and what a zoomed out camera sees around it, from the
/// backdrop's origin. Scenery files also hold things far outside of it.
const BACKDROP_AREA: Rect = Rect {
    x0: -1200,
    y0: -1200,
    x1: 5000,
    y1: 4000,
};
/// The Builder Base's backdrops start further up and to the left.
const BUILDER_AREA: Rect = Rect {
    x0: -3000,
    y0: -3000,
    x1: 5000,
    y1: 3500,
};
/// The same area as at home from the origin of the grass, which sits at (1882, 1165) on the backdrop.
const GRASS_AREA: Rect = Rect {
    x0: -3082,
    y0: -2365,
    x1: 3118,
    y1: 2835,
};

pub fn selection(game: &Game) -> Result<Selection> {
    let mut sets = vec![
        whole("buildings", "buildings", 8),
        whole("buildings2", "buildings2", 8),
    ];
    sets.extend(states(game)?);
    sets.push(whole("building_bases", "building_bases", 8));
    sets.extend(["decos", "decos2"].map(|n| whole(&format!("decos/{n}"), n, 2)));
    let characters = CHARACTERS.map(String::from).into_iter();
    let characters: BTreeSet<String> = characters.chain(troops(game)?).collect();
    // Enough of every movement, because units are found by how they look.
    let character = |n: &String| whole(&format!("characters/{n}"), n, 8);
    sets.extend(characters.iter().map(character));
    sets.extend(EFFECTS.map(|n| whole(&format!("effects/{n}"), n, 6)));
    sets.push(set("projectiles", projectiles(game)?, 8));
    let builder = |n: &str| whole(&format!("characters_builder/{n}"), n, 8);
    sets.extend(BUILDER_CHARACTERS.map(builder));
    let overlays = Clips::Named(OVERLAYS.map(String::from).to_vec());
    sets.push(set(
        "overlays",
        vec![part("sc/ui.sc", overlays, SPRITE_AREA)],
        4,
    ));
    sets.push(set(
        "health_bars",
        vec![part("sc/ui.sc", named(&HEALTH_BARS), SPRITE_AREA)],
        21,
    ));
    sets.extend(hud(game)?);
    sets.extend(sceneries(game)?);
    Ok(Selection {
        tables: game
            .files()
            .filter(|n| n.ends_with(".csv"))
            .map(String::from)
            .collect(),
        files: [
            ("font/Supercell-Magic_5.ttf", "font/Supercell-Magic.ttf"),
            ("font/CCBackBeat-Light_5.ttf", "font/CCBackBeat-Light.ttf"),
        ]
        .map(|(from, to)| (from.into(), to.into()))
        .into_iter()
        .chain(models(game)?)
        .collect(),
        sets,
    })
}

/// Skins per hero, the default one included. The game has up to 90. Pets and
/// the troops that are 3D have one each.
const SKINS: usize = 12;

/// Everything that fights and is 3D: shape, poses, textures and the game's light.
fn models(game: &Game) -> Result<Vec<(String, String)>> {
    let all: BTreeSet<&str> = game.files().collect();
    let mut files: BTreeSet<String> = all
        .iter()
        .filter(|f| f.starts_with("sc3d/guardian") && !f.contains(".loda"))
        .map(|f| f.to_string())
        .collect();
    files.extend(["env_game", "irradiance_game"].map(|f| format!("sc3d/{f}.png")));

    let animations = animations(&game.text("csv/animations.csv")?, ".glb")?;
    let skins = game.table("logic/skins.csv")?;
    let characters: BTreeSet<&String> = skins.iter().filter_map(|r| r.get("Character")).collect();
    for character in characters {
        let (default, other): (Vec<&Row>, Vec<&Row>) = skins
            .iter()
            .filter(|r| r.get("Character") == Some(character))
            .partition(|r| r.get("IsDefaultSkin").is_some_and(|v| v == "TRUE"));
        // Spread over all years, because newer skins look different.
        let step = other.len().div_ceil(SKINS - 1).max(1);
        for skin in default
            .into_iter()
            .take(1)
            .chain(other.into_iter().step_by(step))
        {
            let columns = [
                "Geometry",
                "Texture",
                "NormalMap",
                "MaterialMap",
                "EmissionMap",
            ];
            files.extend(columns.iter().filter_map(|c| skin.get(*c).cloned()));
            let poses = skin.get("Animation").and_then(|a| animations.get(a));
            // Those of the Builder Base stay where they fell.
            let fallen = character.starts_with("BB ").then_some("_stunned1");
            for path in poses.into_iter().flatten() {
                if ["_idle1", "_walk1", "_fly1", "_sleep1", "_attack1"]
                    .iter()
                    .chain(&fallen)
                    .any(|p| path.contains(p))
                {
                    files.insert(path.clone());
                    // The Grand Warden hovers in air mode.
                    files.insert(path.replace("_ig_", "_ig_fly_"));
                }
            }
        }
    }
    Ok(files
        .into_iter()
        .filter(|f| all.contains(f.as_str()))
        .map(|f| {
            let to = f.replace("sc3d/", "models/").replace(".sctx", ".png");
            (f, to)
        })
        .collect())
}

/// The sprite files of everything that fights in the home village: troops, also
/// super and event ones, siege machines and what they summon.
fn troops(game: &Game) -> Result<BTreeSet<String>> {
    let animations = animations(&game.text("csv/animations.csv")?, ".sc")?;
    let rows = game.table("logic/characters.csv")?;
    let buildings = game.table("logic/buildings.csv")?;
    // Those on towers have animations of their own.
    let on_towers = buildings.iter().filter_map(|r| r.get("DefenderCharacter"));
    let home = rows.iter().filter(|r| {
        let is = |column: &str, value| r.get(column).is_some_and(|v| v == value);
        !is("VillageType", "1") && !is("Deprecated", "TRUE")
    });
    let files = home
        .filter_map(|r| r.get("Animation"))
        .chain(on_towers)
        .filter_map(|name| animations.get(name))
        .flatten();
    Ok(files
        .filter_map(|f| f.strip_prefix("sc/")?.strip_suffix(".sc"))
        .filter(|name| name.starts_with("chr_"))
        .map(String::from)
        .collect())
}

/// What defenses and units shoot, with the shadows.
fn projectiles(game: &Game) -> Result<Vec<Part>> {
    let mut clips: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for row in game.table("logic/projectiles.csv")? {
        for (file, clip) in [("SWF", "ExportName"), ("ShadowSWF", "ShadowExportName")] {
            if let (Some(file), Some(clip)) = (row.get(file), row.get(clip)) {
                clips.entry(file.clone()).or_default().insert(clip.clone());
            }
        }
    }
    let parts = clips.into_iter();
    Ok(parts
        .map(|(sc, names)| part(&sc, Clips::Named(names.into_iter().collect()), SPRITE_AREA))
        .collect())
}

/// The files of every animation that end in `kind`: poses in `.glb` files or
/// sprites in `.sc` files. Its table has no column names.
fn animations(text: &[u8], kind: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut name = String::new();
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text);
    for record in reader.records() {
        let record = record?;
        if let Some(new) = record.get(0).filter(|v| !v.is_empty()) {
            name = new.into();
        }
        let files = record.iter().filter(|v| v.ends_with(kind));
        out.entry(name.clone())
            .or_default()
            .extend(files.map(String::from));
    }
    Ok(out)
}

fn set(dir: &str, parts: Vec<Part>, frames: usize) -> Set {
    Set {
        dir: dir.into(),
        parts,
        pose: Pose::default(),
        only_posed: false,
        frames,
        scale: 1,
    }
}

fn part(sc: &str, clips: Clips, area: Rect) -> Part {
    Part {
        sc: sc.into(),
        clips,
        area,
    }
}

/// Everything in one `.sc` file.
fn whole(dir: &str, name: &str, frames: usize) -> Set {
    set(
        dir,
        vec![part(&format!("sc/{name}.sc"), Clips::All, SPRITE_AREA)],
        frames,
    )
}

/// Buildings in the states the game sets from code.
fn states(game: &Game) -> Result<Vec<Set>> {
    let mut exports: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in game.table("logic/buildings.csv")? {
        let Some(sc) = row.get("SWF") else {
            continue;
        };
        // The Multi Gear Tower's other mode is an export of its own.
        for column in ["ExportName", "AlternateExportName"] {
            let Some(export) = row.get(column) else {
                continue;
            };
            let list = exports.entry(sc.clone()).or_default();
            if !list.contains(export) {
                list.push(export.clone());
            }
        }
    }
    let huts: Vec<String> = exports
        .values()
        .flatten()
        .filter(|e| e.starts_with("worker_building_armed"))
        .cloned()
        .collect();
    let parts: Vec<Part> = exports
        .into_iter()
        .map(|(sc, e)| part(&sc, Clips::Named(e), SPRITE_AREA))
        .collect();
    let state = |name: String, pose| Set {
        pose,
        only_posed: true,
        ..set(&format!("states/{name}"), parts.clone(), 8)
    };
    let pin = |child: &str, at| Pose {
        pin: vec![(child.into(), at)],
        hide: Vec::new(),
    };
    let mut out = Vec::new();
    for fill in [0.3, 0.65, 0.99] {
        out.push(state(format!("fill{fill}"), pin("resource", fill)));
    }
    for k in 1..16 {
        out.push(state(format!("aim{k}"), pin("turret", f64::from(k) / 16.0)));
    }
    // Builder's Huts keep their weapon inside until someone attacks.
    out.push(Set {
        parts: vec![part("sc/buildings.sc", Clips::Named(huts), SPRITE_AREA)],
        ..state(
            "closed".into(),
            Pose {
                pin: vec![("turret_load".into(), 0.0)],
                hide: ["turret", "builder_out"].map(String::from).to_vec(),
            },
        )
    });
    let hide = ["ammo", "turret_load"].map(String::from).to_vec();
    out.push(state(
        "empty".into(),
        Pose {
            pin: Vec::new(),
            hide,
        },
    ));
    Ok(out)
}

/// The parts of the screen around the village. Text is up to the generator.
fn hud(game: &Game) -> Result<Vec<Set>> {
    let from = |sc: &str, dir: &str, clips: Clips, hide: &[&str], frames| Set {
        pose: hide_all(hide),
        scale: 2,
        ..set(
            &format!("hud/{dir}"),
            vec![part(sc, clips, SPRITE_AREA)],
            frames,
        )
    };
    let ui = |dir: &str, clips: &[&str], hide: &[&str], frames| {
        from("sc/ui.sc", dir, named(clips), hide, frames)
    };
    let mut out = vec![
        from("sc/hud.sc", "home", Clips::All, &HIDDEN_AT_HOME, 8),
        from(
            "sc/hud.sc",
            "badge",
            named(&["event_tray_notification"]),
            &[],
            1,
        ),
        ui(
            "battle",
            &[
                "attack_menu",
                "attack_time",
                "end_battle_item",
                "hud_hint",
                "icon_dark_elixir1",
                "icon_elixir1",
                "icon_gold1",
                "maxed_troops_item",
                "potion_of_heroic",
                "potion_of_strenght",
                "tutorial_arrow",
            ],
            &[
                "item_area_bg",
                "gradient_left",
                "gradient_right",
                "scroll_left",
                "scroll_right",
                "hard_mode",
            ],
            1,
        ),
        // The strip behind the troop cards.
        ui(
            "strip",
            &["attack_menu"],
            &[
                "next_match",
                "gradient_left",
                "gradient_right",
                "scroll_left",
                "scroll_right",
            ],
            1,
        ),
        // Without the player's level, which covers the picture on the button.
        from(
            "sc/hud.sc",
            "profile",
            named(&["hud_button_profile"]),
            &[&HIDDEN_AT_HOME[..], &["xp_badge"]].concat(),
            1,
        ),
        ui("stars", &["star_icon"], &[], 24),
        ui("empty_slot", &["unit_empty"], &[], 1),
    ];
    // Without and with dark elixir.
    for (dir, other) in [("loot", "available_loot2"), ("loot_dark", "available_loot")] {
        let hidden = [&HIDDEN_ON_LOOT[..], &[other]].concat();
        out.push(ui(dir, &["ui_top_left_visit"], &hidden, 1));
    }
    // Cards are made of layers: one color, and a taller one while an ability is ready.
    for (dir, clip, layer) in CARDS {
        let hidden: Vec<&str> = CARD_LAYERS
            .iter()
            .filter(|l| **l != layer)
            .chain(&HIDDEN_ON_CARDS)
            .copied()
            .collect();
        out.push(ui(&format!("cards/{dir}"), &[clip], &hidden, 1));
    }
    // Resource bars. Their timeline starts full. The second frame has dark elixir.
    let bars = |dir: &str, hide: &[&str], pin: (&str, f64), frames| {
        let hidden = [&HIDDEN_BARS[..], hide].concat();
        let clips = named(&["hud_resource_bars_bm"]);
        let mut set = from("sc/hud.sc", dir, clips, &hidden, frames);
        set.pose.pin = vec![(pin.0.into(), pin.1)];
        set
    };
    out.push(bars("bars_full", &["shield_counter"], ("bar", 0.0), 4));
    out.push(bars("bars_empty", &["shield_counter"], ("bar", 1.0), 4));
    let others = [
        "gold_counter",
        "elixir_counter",
        "dark_elixir_counter",
        "gem_counter",
    ];
    for (k, name) in ["shield", "guard", "both", "none"].iter().enumerate() {
        let pin = ("shield_icons", k as f64 / 4.0);
        out.push(bars(&format!("shields/{name}"), &others, pin, 1));
    }
    // Who the two builder counters stand for.
    for k in 0..6 {
        let dir = format!("builders/{k}");
        let button = named(&["hud_button_build", "hud_button_build_neutral"]);
        let mut set = from("sc/hud.sc", &dir, button, &HIDDEN_AT_HOME, 2);
        set.pose.pin = vec![("builder_icons".into(), f64::from(k) / 6.0)];
        out.push(set);
    }
    // The damage bar starts empty.
    for (dir, fill) in [("damage_empty", 0.0), ("damage_full", 1.0)] {
        let hidden = ["star1", "star2", "star3", "treasure", "medal_event"];
        let mut bar = ui(dir, &["overall_damage_progress"], &hidden, 1);
        bar.pose.pin = vec![("progress_bar".into(), fill)];
        out.push(bar);
    }
    let ui_clips = game.clips("sc/ui.sc")?;
    let matching = |start: &str, end: &str| {
        let names = ui_clips.iter().map(|c| &c.0);
        let names = names.filter(|n| n.starts_with(start) && n.ends_with(end));
        Clips::Named(names.cloned().collect())
    };
    let leagues = matching("icon_2025_league_small_", "");
    out.push(from("sc/ui.sc", "leagues", leagues, &[], 1));
    let halls = matching("th_lvl", "_icon");
    out.push(from("sc/ui.sc", "halls", halls, &[], 1));
    let mut icons = Vec::new();
    for table in ["characters", "spells", "heroes"] {
        for row in game.table(&format!("logic/{table}.csv"))? {
            if let Some(icon) = row.get("IconExportName")
                && !icon.is_empty()
                && !icons.contains(icon)
            {
                icons.push(icon.clone());
            }
        }
    }
    out.push(from("sc/ui.sc", "icons", Clips::Named(icons), &[], 1));
    // Heroes and siege machines on the field, with their health in tenths.
    for tenths in 0..=10 {
        for (kind, start, end) in [
            ("hero", "icon_hero_", "_ability1"),
            ("siege", "icon_unit_siege_machine_", "_ability"),
        ] {
            let dir = format!("health{tenths}/{kind}");
            let mut set = from("sc/ui.sc", &dir, matching(start, end), &[], 1);
            let at = f64::from(tenths) / 10.0;
            set.pose.pin = vec![(format!("{kind}_health_bar"), at)];
            out.push(set);
        }
    }
    // The light around the selected card.
    out.push(ui("selected", &["unit_highlight"], &[], 9));
    Ok(out)
}

/// Folder, clip and the layer that's shown.
const CARDS: [(&str, &str, &str); 7] = [
    ("unit", "unit_slot", "attack_button"),
    ("spell", "spell_slot", "attack_button"),
    ("siege", "siege_slot", "attack_button"),
    ("siege_ability", "siege_slot", "attack_button_ability"),
    ("hero", "hero_slot", "attack_button"),
    ("hero_ability", "hero_slot", "attack_button_ability"),
    // Only the level's badge.
    ("level", "unit_slot", ""),
];

const CARD_LAYERS: [&str; 6] = [
    "attack_button",
    "attack_button_2",
    "attack_button_3",
    "attack_button_4",
    "attack_button_5",
    "attack_button_ability",
];

const HIDDEN_ON_CARDS: [&str; 6] = [
    "swap_button",
    "icon_storage",
    "highlight",
    "clan_badge",
    "hero_ability_charges",
    "recall_anim",
];

const HIDDEN_AT_HOME: [&str; 7] = [
    "notification",
    "treasure",
    "cog",
    "live_banner",
    "discount_bubble",
    "point_multiplier",
    "number_of_entrys_dark",
];

const HIDDEN_ON_LOOT: [&str; 11] = [
    "if_lost",
    "score",
    "resource",
    "visit_score",
    "button_leaderboards",
    "xp",
    "spectators",
    "level_icon",
    "emote",
    "player_profile_info",
    "button_report_layout",
];

/// Bars and counters that belong to other screens.
const HIDDEN_BARS: [&str; 11] = [
    "villager_counter",
    "goblin_builder",
    "magic_item_timer_01",
    "magic_item_timer_02",
    "treasury_container_small",
    "treasury_container_large",
    "shiny_ore_counter",
    "glowy_ore_counter",
    "starry_ore_counter",
    "bb_elixir_counter",
    "bb_gold_counter",
];

fn named(clips: &[&str]) -> Clips {
    Clips::Named(clips.iter().map(|c| c.to_string()).collect())
}

fn hide_all(names: &[&str]) -> Pose {
    Pose {
        pin: Vec::new(),
        hide: names.iter().map(|n| n.to_string()).collect(),
    }
}

/// Every scenery: backdrop and grass, and its own ground patches. Those of the
/// Builder Base have a folder of their own.
fn sceneries(game: &Game) -> Result<Vec<Set>> {
    let mut out = Vec::new();
    for row in game.table("logic/village_backgrounds.csv")? {
        let get = |column: &str| row.get(column).map(String::as_str);
        let (Some(name), Some(backdrop)) = (get("Name"), get("SWF")) else {
            continue;
        };
        let (folder, area) = match get("HomeType") {
            Some("HOME") => ("sceneries", BACKDROP_AREA),
            Some("BB") => ("sceneries_builder", BUILDER_AREA),
            _ => continue,
        };
        let dir = format!("{folder}/{}", name.replace(' ', "_"));
        if out.iter().any(|s: &Set| s.dir == dir) {
            // Further rows of a scenery list other things, like parallax layers.
            continue;
        }
        let from = get("Foreground").unwrap_or("Player_Background").to_string();
        let mut parts = vec![part(
            backdrop,
            Clips::Renamed {
                from,
                to: "backdrop".into(),
            },
            area,
        )];
        if let Some(sc) = get("BaseSWF") {
            let grass = Clips::Renamed {
                from: "Player_village_bg".into(),
                to: "grass".into(),
            };
            parts.push(part(sc, grass, GRASS_AREA));
        }
        if let Some(sc) = get("BuildingBasesSWF") {
            out.push(set(
                &format!("{dir}/bases"),
                vec![part(sc, Clips::All, SPRITE_AREA)],
                1,
            ));
        }
        out.push(set(&dir, parts, 3));
    }
    Ok(out)
}
