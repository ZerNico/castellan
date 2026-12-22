//! What the bot has to know before it can play: the game's font, tables and
//! unit pictures, and the detector with its list of buildings.

use std::collections::HashMap;
use std::path::Path;

use coc_assets::tables;
use coc_vision::{Detector, Kind, Lettering, Picture, Units, cards};

pub struct Known {
    pub lettering: Lettering,
    pub units: Units,
    pub detector: Detector,
    /// The detector's classes.
    pub kinds: Vec<Kind>,
    /// How many tiles each defense shoots.
    pub reach: HashMap<String, f64>,
}

type Error = Box<dyn std::error::Error + Send + Sync>;

impl Known {
    /// Loads everything from the data folder.
    pub fn load(data: &Path) -> Result<Self, Error> {
        let assets = data.join("assets");
        let detector = data.join("models/detector.onnx");
        let classes = data.join("dataset/attack_coco/classes.json");
        let font = std::fs::read(assets.join("font/Supercell-Magic.ttf"))?;
        let rows = table(&assets, "buildings")?;
        let mut sizes: HashMap<&str, i32> = HashMap::new();
        let mut reach = HashMap::new();
        for row in &rows {
            let Some(name) = row.get("Name") else {
                continue;
            };
            let number = |key| row.get(key).and_then(|v| v.parse::<i32>().ok());
            if let Some(size) = number("Width") {
                sizes.entry(name).or_insert(size);
            }
            if let Some(range) = number("AttackRange") {
                reach
                    .entry(name.clone())
                    .or_insert(f64::from(range) / 100.0);
            }
        }
        let names: Vec<String> = serde_json::from_slice(&std::fs::read(classes)?)?;
        let kind = |name: String| {
            let size = sizes.get(name.as_str()).copied();
            let size = size.ok_or_else(|| format!("no size for {name}"))?;
            Ok::<_, Error>(Kind { name, size })
        };
        Ok(Self {
            lettering: Lettering::new(font)?,
            units: units(&assets)?,
            detector: Detector::open(&detector)?,
            kinds: names.into_iter().map(kind).collect::<Result<_, _>>()?,
            reach,
        })
    }
}

fn table(assets: &Path, name: &str) -> Result<Vec<HashMap<String, String>>, Error> {
    let table = std::fs::read(assets.join(format!("tables/logic/{name}.csv")))?;
    Ok(tables::rows(&table).map_err(|e| e.to_string())?)
}

/// The units' pictures with their names in the game's tables.
pub fn units(assets: &Path) -> Result<Units, Error> {
    #[derive(serde::Deserialize)]
    struct Manifest {
        exports: Vec<Export>,
    }
    #[derive(serde::Deserialize)]
    struct Export {
        name: String,
        file: String,
        origin_x: f64,
        origin_y: f64,
    }
    let folder = assets.join("hud/icons");
    let manifest = std::fs::read(folder.join("manifest.json"))?;
    let mut icons: HashMap<String, Export> = serde_json::from_slice::<Manifest>(&manifest)?
        .exports
        .into_iter()
        .map(|export| (export.name.clone(), export))
        .collect();
    let mut pictures = Vec::new();
    for name in ["characters", "spells", "heroes"] {
        for row in table(assets, name)? {
            // Some share a picture, like a Golem and its Golemites. The first
            // one is what's on a card.
            let icon = row.get("IconExportName").and_then(|v| icons.remove(v));
            let (Some(icon), Some(unit)) = (icon, row.get("Name")) else {
                continue;
            };
            let kind = match name {
                "spells" => cards::Kind::Spell,
                "heroes" => cards::Kind::Hero,
                _ if icon.name.contains("siege") => cards::Kind::Siege,
                _ => cards::Kind::Troop,
            };
            let file = std::io::BufReader::new(std::fs::File::open(folder.join(&icon.file))?);
            let mut reader = png::Decoder::new(file).read_info()?;
            let size = reader.output_buffer_size().ok_or("a huge picture")?;
            let mut rgba = vec![0; size];
            let info = reader.next_frame(&mut rgba)?;
            if info.color_type != png::ColorType::Rgba {
                return Err(format!("{} isn't RGBA", icon.file).into());
            }
            pictures.push(Picture {
                name: unit.clone(),
                kind,
                width: info.width as usize,
                height: info.height as usize,
                rgba,
                origin: (icon.origin_x, icon.origin_y),
            });
        }
    }
    Ok(Units::new(&pictures))
}
