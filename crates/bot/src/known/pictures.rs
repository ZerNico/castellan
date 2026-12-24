//! The game's own pictures that screens are compared with.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use coc_vision::base::looks::{Look, Looks};
use coc_vision::screens::cards;
use coc_vision::{Bubbles, Image, Picture, Resource, Units};

use super::Error;
use super::stats::table;

#[derive(serde::Deserialize)]
struct Manifest {
    exports: Vec<Export>,
}

#[derive(serde::Deserialize)]
pub(super) struct Export {
    pub(super) name: String,
    pub(super) file: String,
    #[serde(default)]
    origin_x: f64,
    #[serde(default)]
    origin_y: f64,
}

/// What's in a folder of exported pictures, by name.
pub(super) fn exports(folder: &Path) -> Result<HashMap<String, Export>, Error> {
    let manifest = std::fs::read(folder.join("manifest.json"))?;
    let exports = serde_json::from_slice::<Manifest>(&manifest)?.exports;
    let named = exports
        .into_iter()
        .map(|export| (export.name.clone(), export));
    Ok(named.collect())
}

pub(super) fn image(folder: &Path, export: &Export) -> Result<Image, Error> {
    let first = images(folder, export, 1)?.pop();
    first.ok_or_else(|| format!("{} is empty", export.file).into())
}

/// The first and then every third frame of an animation, `most` of them. Those
/// that only change a part of the picture are left out.
pub(super) fn images(folder: &Path, export: &Export, most: usize) -> Result<Vec<Image>, Error> {
    let file = std::io::BufReader::new(std::fs::File::open(folder.join(&export.file))?);
    let mut reader = png::Decoder::new(file).read_info()?;
    let mut rgba = vec![0; reader.output_buffer_size().ok_or("a huge picture")?];
    let frames = reader
        .info()
        .animation_control()
        .map_or(1, |a| a.num_frames);
    let size = reader.info().size();
    let mut out = Vec::new();
    for i in 0..frames as usize {
        let info = reader.next_frame(&mut rgba)?;
        if info.color_type != png::ColorType::Rgba {
            return Err(format!("{} isn't RGBA", export.file).into());
        }
        if i % 3 == 0 && (info.width, info.height) == size {
            out.push(Image {
                width: info.width as usize,
                height: info.height as usize,
                rgba: rgba.clone(),
                origin: (export.origin_x, export.origin_y),
            });
        }
        if out.len() == most {
            break;
        }
    }
    Ok(out)
}

/// The bubbles over buildings with something to collect.
pub fn bubbles(assets: &Path, height: usize) -> Result<Bubbles, Error> {
    let folder = assets.join("overlays");
    let exports = exports(&folder)?;
    let mut pictures = Vec::new();
    for (name, resource) in [
        ("gold", Resource::Gold),
        ("elixir", Resource::Elixir),
        ("dark_elixir", Resource::DarkElixir),
        ("gem", Resource::Gems),
        ("gold2", Resource::BuilderGold),
        ("elixir2", Resource::BuilderElixir),
    ] {
        for (end, full) in [("", false), ("_full", true)] {
            let name = format!("building_resources_{name}{end}");
            let export = exports.get(&name).ok_or_else(|| format!("no {name}"))?;
            pictures.push((resource, full, image(&folder, export)?));
        }
    }
    let name = "building_clock_tower_boost_now";
    let export = exports.get(name).ok_or_else(|| format!("no {name}"))?;
    pictures.push((Resource::ClockTower, false, image(&folder, export)?));
    Ok(Bubbles::new(&pictures, height))
}

/// Every look of an elixir collector: each level, from empty to full.
pub fn collectors(assets: &Path) -> Result<Looks, Error> {
    let states = [
        ("buildings", 0),
        ("states/fill0.3", 30),
        ("states/fill0.65", 65),
        ("states/fill0.99", 100),
    ];
    looks(assets, "Elixir Collector", &states)
}

/// A Town Hall of each level.
pub fn halls(assets: &Path) -> Result<Looks, Error> {
    looks(assets, "Town Hall", &[("buildings", 0)])
}

/// A building's pictures of every level, from folders with how full it is there.
pub(super) fn looks(
    assets: &Path,
    building: &str,
    folders: &[(&str, u32)],
) -> Result<Looks, Error> {
    let rows = table(assets, "buildings")?;
    let first = rows
        .iter()
        .position(|row| row.get("Name").is_some_and(|name| name == building));
    let own = rows[first.ok_or_else(|| format!("no {building}"))?..]
        .iter()
        .enumerate();
    // Only a building's first row has its name.
    let own = own.take_while(|(i, row)| {
        let name = row.get("Name").map_or("", String::as_str);
        *i == 0 || name.is_empty() || name == building
    });
    let own: Vec<_> = own.map(|(_, row)| row).collect();
    let mut looks = Vec::new();
    for (folder, fill) in folders {
        let folder = assets.join(folder);
        let exports = exports(&folder)?;
        for (i, row) in own.iter().enumerate() {
            if let Some(export) = row.get("ExportName").and_then(|name| exports.get(name)) {
                let images = images(&folder, export, 4)?.into_iter();
                looks.extend(images.map(|image| Look {
                    level: i as u32 + 1,
                    fill: *fill,
                    image,
                }));
            }
        }
    }
    Ok(Looks::new(building, looks))
}

/// The units' pictures with their names in the game's tables.
pub fn units(assets: &Path) -> Result<Units, Error> {
    let folder = assets.join("hud/icons");
    let icons = exports(&folder)?;
    let mut taken = HashSet::new();
    let mut pictures = Vec::new();
    for name in ["characters", "spells", "heroes"] {
        for row in table(assets, name)? {
            // Some share a picture, like a Golem and its Golemites. The first
            // one is what's on a card, in each village.
            let icon = row.get("IconExportName").and_then(|v| icons.get(v));
            let (Some(icon), Some(unit)) = (icon, row.get("Name")) else {
                continue;
            };
            if !taken.insert((&icon.name, unit.starts_with("BB "))) {
                continue;
            }
            let kind = match name {
                "spells" => cards::Kind::Spell,
                "heroes" => cards::Kind::Hero,
                _ if icon.name.contains("siege") => cards::Kind::Siege,
                _ => cards::Kind::Troop,
            };
            pictures.push(Picture {
                name: unit.clone(),
                kind,
                image: image(&folder, icon)?,
            });
        }
    }
    Ok(Units::new(&pictures))
}
