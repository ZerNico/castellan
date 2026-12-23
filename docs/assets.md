# Game assets

`crates/assets` downloads Clash of Clans' files from the game's own asset server and exports sprites, data tables and the font. It needs no APK, device or other tools.

    cargo run --release -p coc-assets -- setup

This makes everything training needs. Run it again any time: it only redoes what changed. For development:

    coc-assets sets                          # list the sets
    coc-assets export buildings sceneries/Summer tables
    coc-assets export states --frames 2 --force
    coc-assets setup --sha <version>         # another game version
    coc-assets clips sc/ui.sc                # list a file's clips
    coc-assets clips sc/ui.sc unit_slot      # what a clip is made of

`--out`, `--cache` and `--no-keep` choose where things go and whether downloads stay.

## Library

The command is a thin layer over a library. A `Selection` is plain data that lists tables, files to copy and sets of clips. Each set has its own frame limit (1 makes stills), pinned or hidden parts, scale and canvas limit. `training::selection` builds the one for `setup`. `examples/town_halls.rs` is a small one: a still per Town Hall level and the logic tables, downloads deleted afterwards.

`Game::export` downloads only what the selection needs. It reads a `.sc` file, finds which texture sheets the chosen clips draw from, and skips the others. Progress comes through a callback, errors as return values.

## Output

Everything is in `data/assets` (`$COC_DATA/assets`):

| Folder | Content |
| --- | --- |
| `buildings/`, `buildings2/` | every building, wall, trap and obstacle clip |
| `building_bases/` | default ground patches |
| `states/<state>/` | buildings with `fill0.3`, `fill0.65`, `fill0.99`, `aim1` to `aim15`, `empty` or `closed` |
| `decos/<file>/` | decorations |
| `characters/<file>/` | everything that fights at home: troops, also super and event ones, siege machines, what they summon |
| `effects/<file>/` | spells, shots and explosions |
| `projectiles/` | what defenses and units shoot, pointing down |
| `health_bars/` | the bars over hurt units, from empty to full |
| `characters_builder/<file>/` | the Builder Base's troops |
| `models/` | 3D models, poses, textures and light of the Guardians, heroes, pets and a few troops. `python -m gen.models` draws sprites from them |
| `overlays/` | bubbles, bars and icons over buildings |
| `hud/<part>/` | buttons, bars, troop cards and icons around the village, at twice their size and without text |
| `sceneries/<name>/` | `backdrop.png` and `grass.png`. Sceneries without grass use HomeDefault's |
| `sceneries/<name>/bases/` | the scenery's own ground patches, if it has any |
| `sceneries_builder/<name>/` | the same for the Builder Base. The origin is the village's middle |
| `tables/<path>` | decoded CSV tables, like `tables/logic/buildings.csv` |
| `font/` | the game's two fonts |
| `cache/` | downloads, named by their SHA-1 |

Every sprite folder has a `manifest.json`:

    {
      "exports": [
        { "name": "cannon_lvl1", "file": "cannon_lvl1.png", "frames": 8,
          "width": 100, "height": 90, "origin_x": 50, "origin_y": 20 }
      ],
      "missing": ["requested clips the game doesn't have"],
      "sources": { "sc/buildings.sc": "sha-1" }
    }

- `origin_x` and `origin_y` are where the clip's (0, 0) is in the image. It can be outside. For buildings it's the top corner of the footprint.
- Images are PNG with straight alpha, cropped to what's visible. Clips with several frames are animated PNGs where every frame has the full size. Pillow reads both: `n_frames`, `seek`, `convert("RGBA")`.
- Clips that draw nothing are a transparent pixel.
- `frames` counts the different frames. They're spread evenly over the timeline: up to 21 for health bars, 8 for buildings and characters, 6 for effects, 4 for overlays, 3 for sceneries, 2 for decorations, 1 for a scenery's ground patches.
- `scale` is how many pixels a unit of the clip has, if it isn't 1. Sizes and origins are in pixels, texts in units.
- `texts` lists where the game writes text on a clip: name, font, size, area from the clip's (0, 0), alignment, color and outline color. The text itself isn't drawn.
- Several names can share a file. Always go through the manifest.
- `clipped` is set when something was outside the canvas limit. Scenery files hold things tens of thousands of pixels away from the village.

Light that the game adds on top (fire, glows, smoke) can't be stored exactly in an image with alpha. On top of a building it's exact. Beyond its edge it gets just enough alpha to keep its color.

## Formats

Worked out from the files themselves. All numbers are little endian.

**Server.** `https://game-assets.clashofclans.com/<sha>/fingerprint.json` lists every file with its SHA-1. Most `.sc` and `.sctx` files are `base-attachments/<id>.scattachment`: u32 version, u32 header size, u32 name length, a name like `source_assets:/sc/buildings.sc`, then the file at the header size.

**`data/assetdata.scindex`** maps names to attachments, so nobody has to open them all. u32 version, 16 byte bundle id, u32 asset count (twice), a 16 byte id per asset, a flag byte per asset followed by a length and name if it's 1. Then u32 group count, and per group its kind, u32 entry count and entries. An entry is u32 asset number, 8 bytes, u32 size, then `size` bytes: u32 (padding + 3), padding, 8 bytes and a FlatBuffers table.

- `swf-texture`: attachment id.
- `swf`: path, attachment id, list of textures (file name, asset number).

**Tables.** `Sig:`, 64 bytes, then LZMA with 5 property bytes and a u32 size. The first row has names, the second types. Rows without a name continue the one above.

**`.sc`, version 6.** `SC`, u32 version, 2 bytes, u32 header size, a FlatBuffers header, then a zstd frame (its size is header field 11). Unpacked it's seven FlatBuffers, each after its u32 size:

1. Storage: strings (field 0), frame elements (4, u16 child, matrix, color; 7, the same in u32 for large clips), points (5, f32 x and y, u16 u and v), banks (6). A bank has matrices (0, six f32: a b c d tx ty), colors (1, 7 bytes: multiply red, green, blue, alpha, add red, green, blue), or instead of the first small matrices (2, six i16: a b c d in 1/1024, tx ty in 1/20). Header fields 0 and 1 are 1 for floats, 2 and 3 for small ones.
2. Exports: object ids and name numbers.
3. Text fields, 40 bytes each: u16 id, font name (u32 at 4), four i16 for the area (8), color as blue, green, red, alpha (16), outline color (20), flags (32, 0x20 is an outline), alignment (33: low bits 0 left, 1 right, 2 center, 0x10 vertically centered) and size (34).
4. Shapes: id and triangle strips (u32 unknown, texture, point count, first point).
5. Clips: id (0), frame rate (2), child ids (5), child names (6), child blend modes (7), frames (8, u32 element count and label), first element (9 in the u16 elements or 13 in the u32 ones, counted in values, not elements), bank (10), stretch area (11). A clip with a stretch area keeps its corners when it's resized, only the middle part stretches. Areas are in the storage (3, four f32: left, top, right, bottom). All bits set as matrix or color means none.
6. Modifiers: 38 starts a mask, 39 its content, 40 ends it.
7. Textures: per texture an optional small version (0) and the full one (1), with width (2), height (3), and either an embedded `.sctx` (4) or a file name (5).

Blend modes are numbered like in SWF: 3 multiply, 4 screen, 8 add.

A child clip runs on its own timeline. The game's code holds or hides some named ones: `resource` (fill level), `turret` (aim), `ammo` and `turret_load` (loaded or empty).

**`.sctx`.** u32 header size, a FlatBuffers header (pixel format 1, width 2, height 3, data size 7), u32 size and a table of mip levels, then the pixels. They're zstd compressed if they're shorter than the data size, and otherwise padded in front to a multiple of 16. Pixel formats are Metal's numbers, mostly 204 (ASTC 4x4) and 208 (ASTC 6x6). Colors are premultiplied with alpha.
