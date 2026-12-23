//! Command line for the exporter: `setup` exports everything training needs.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use coc_assets::{Config, Error, Game, Progress, Result, Selection, playing, training};

const USAGE: &str = "\
Usage: coc-assets setup [options]          download and export everything training needs
       coc-assets play [options]           only what the bot needs to play
       coc-assets export SET... [options]  only these sets or groups of sets
       coc-assets sets [options]           list the sets
       coc-assets clips FILE [CLIP...]     list a .sc file's clips, or what some are made of

Options:
  --out DIR      output folder, data/assets by default ($CASTELLAN_DATA/assets if CASTELLAN_DATA is set)
  --cache DIR    folder for downloads, cache/ in the output folder by default
  --no-keep      delete the downloads once they're exported
  --sha SHA      game version, the folder name on the asset server
  --frames N     most frames per clip, instead of each set's own limit
  --jobs N       threads for drawing, half the cores by default
  --force        redo sets that are up to date";

struct Args {
    command: String,
    sets: Vec<String>,
    frames: Option<usize>,
    config: Config,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args> {
    let command = args.next().ok_or(USAGE)?;
    let data = std::env::var_os("CASTELLAN_DATA").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"),
        PathBuf::from,
    );
    let mut config = Config::new(data.join("assets"));
    let (mut sets, mut frames, mut cache) = (Vec::new(), None, None);
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| Error::from(format!("{arg} needs a value")))
        };
        let number = |v: String| match v.parse::<usize>() {
            Ok(n) if n > 0 => Ok(n),
            _ => Err(Error::from(format!("{v} isn't a number above 0"))),
        };
        match arg.as_str() {
            "--out" => {
                config.out = value()?.into();
                config.cache = config.out.join("cache");
            }
            "--cache" => cache = Some(value()?.into()),
            "--no-keep" => config.keep_downloads = false,
            "--sha" => config.sha = value()?,
            "--frames" => frames = Some(number(value()?)?),
            "--jobs" => config.jobs = number(value()?)?,
            "--force" => config.force = true,
            _ if arg.starts_with('-') => {
                return Err(format!("unknown option {arg}\n\n{USAGE}").into());
            }
            _ => sets.push(arg),
        }
    }
    config.cache = cache.unwrap_or(config.cache);
    match (command.as_str(), sets.is_empty()) {
        ("setup" | "sets" | "play", true) | ("export" | "clips", false) => Ok(Args {
            command,
            sets,
            frames,
            config,
        }),
        _ => Err(USAGE.into()),
    }
}

/// Keeps the sets with these names, and groups like `sceneries` or `tables`.
fn only(all: Selection, names: &[String]) -> Result<Selection> {
    let is = |path: &str, name: &str| {
        path == name || path.strip_prefix(name).is_some_and(|p| p.starts_with('/'))
    };
    let mut out = Selection::default();
    for name in names {
        let sets = all
            .sets
            .iter()
            .filter(|s| is(&s.dir, name) && !out.sets.iter().any(|o| o.dir == s.dir));
        let sets: Vec<_> = sets.cloned().collect();
        let tables: Vec<_> = all
            .tables
            .iter()
            .filter(|t| is(&format!("tables/{t}"), name))
            .cloned()
            .collect();
        let files: Vec<_> = all
            .files
            .iter()
            .filter(|f| is(&f.1, name))
            .cloned()
            .collect();
        let known = all.sets.iter().any(|s| is(&s.dir, name));
        if !known && tables.is_empty() && files.is_empty() {
            return Err(format!("no set named {name}, list them with `coc-assets sets`").into());
        }
        out.sets.extend(sets);
        out.tables.extend(tables);
        out.files.extend(files);
    }
    Ok(out)
}

fn show(progress: Progress) {
    match progress {
        Progress::Downloaded { files, of, bytes } => {
            if files % 50 == 0 || files == of {
                println!(
                    "downloaded {files} of {of} files, {} MB so far",
                    bytes / 1_000_000
                );
            }
        }
        Progress::Models { .. } => {}
        Progress::Exported { set, manifest } => {
            let cut = manifest.exports.iter().filter(|e| e.clipped).count();
            let notes = [(manifest.missing.len(), "missing"), (cut, "cut off")];
            let notes: String = notes
                .iter()
                .filter(|n| n.0 > 0)
                .map(|(n, what)| format!(", {n} {what}"))
                .collect();
            println!("{set}: {} exports{notes}", manifest.exports.len());
        }
    }
}

fn run() -> Result<()> {
    let args = parse(std::env::args().skip(1))?;
    let start = Instant::now();
    if args.command == "play" {
        return playing::prepare(&args.config.out, &show);
    }
    let game = Game::open(&args.config, &show)?;
    if args.command == "clips" {
        for (name, tree) in game.clips(&args.sets[0])? {
            if args.sets.len() == 1 {
                println!("{name}");
            } else if args.sets[1..].contains(&name) {
                println!("{name}\n{tree}");
            }
        }
        return Ok(());
    }
    let mut selection = training::selection(&game)?;
    if args.command == "sets" {
        let names: BTreeSet<&str> = selection
            .sets
            .iter()
            .map(|s| s.dir.as_str())
            .chain(["font", "tables"])
            .collect();
        names.iter().for_each(|n| println!("{n}"));
        return Ok(());
    }
    println!("game version {}", game.version());
    if args.command == "export" {
        selection = only(selection, &args.sets)?;
    }
    if let Some(n) = args.frames {
        selection.sets.iter_mut().for_each(|s| s.frames = n);
    }
    let report = game.export(&selection)?;
    println!(
        "{} sets exported, {} up to date, {:.1} MB downloaded, {:.0?}",
        report.exported,
        report.current,
        report.downloaded as f64 / 1e6,
        start.elapsed()
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
