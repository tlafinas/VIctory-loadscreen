# VIctory loading-screen mod

Replace the characters, cars, backgrounds and skies of the loading screens with your own
pictures. You drop PNG files into a folder. The mod swaps them in while the game runs.

- **Works with any VIctory fork.** A small script adds the mod to your VIctory source.
  Uninstalling puts every file back exactly as it was.
- **Just PNGs.** You don't need DDS tools or texture converters. The mod converts each picture
  to the game's own format (BC7) and builds every mip level.
- **Automatic fitting.** A cut-out photo of any size lands where the original character stood.
- **The game files stay untouched.** The mod only changes the copy of each texture that VIctory
  sends to the GPU, in memory.
- **No extra dependencies.** It is a single Rust file with its own PNG decoder and BC7 encoder. It
  adds no crates, so `cargo build --locked` still works.

> **No game files are included or provided.** You need your own legally obtained copy of the
> game. See [Legal](#legal).

---

## Contents

- [Compatibility](#compatibility)
- [Quick start](#quick-start)
- [Installing](#installing)
- [Where the pictures go](#where-the-pictures-go)
- [Picture rules](#picture-rules)
- [Layer names and specs](#layer-names-and-specs)
- [Making good pictures](#making-good-pictures)
- [Checking that it worked](#checking-that-it-worked)
- [Settings (environment variables)](#settings-environment-variables)
- [Finding other layers](#finding-other-layers)
- [How it works](#how-it-works)
- [Troubleshooting](#troubleshooting)
- [Uninstalling](#uninstalling)
- [FAQ](#faq)
- [Repository layout](#repository-layout)
- [Contributing](#contributing)
- [Legal](#legal)
- [License](#license)

---

## Compatibility

The mod hooks into `Staging::detile` in `crates/victory-gpu/src/texture.rs`. Every VIctory
fork seen so far has this function. The installer was tested on 12 forks, including
trustno1-coder/VIctory-NVIDIA, Neptune_VI and Victory-Nvidia-optimized. Each install built
cleanly, and each uninstall restored the original files byte for byte. The mod was tested in
the game on trustno1-coder/VIctory-NVIDIA.

If a fork has changed that function too much, the installer stops with a message and changes
nothing.

**Known limits:**

| Situation | Effect |
|---|---|
| A fork that skips the top mip levels (lower texture quality, for example some "low VRAM" forks) | Level 0 is never uploaded, so the layer can't be recognised and is not replaced. Turn the skip off to use the mod. |
| A fork that streams textures on demand and never loads level 0 of a layer | The same: that layer is not replaced. |
| A different game build | The names below may stop matching (see [Finding other layers](#finding-other-layers)). Nothing breaks: unmatched pictures are ignored. |

**Requirements:** a VIctory source checkout that you can already build, and Windows PowerShell
5.1 or later to run the installer. The mod needs nothing beyond what VIctory needs.

---

## Quick start

```powershell
git clone <this repo> victory-loadscreen-mod
cd victory-loadscreen-mod
.\install.ps1 -Victory D:\path\to\VIctory
cd D:\path\to\VIctory
cargo build --release --locked -p victory
mkdir loadscreens
copy C:\my\pictures\guy.png loadscreens\bridge_character.png
```

Start the game the way you normally do. The next time the bridge loading screen appears, your
picture is in it.

---

## Installing

### With the installer (recommended)

```powershell
.\install.ps1 -Victory C:\path\to\VIctory
```

`-Victory` is the folder that holds `Cargo.toml` and `crates\`. The installer:

1. copies `texmod.rs` to `crates\victory-gpu\src\texmod.rs`, and
2. adds three lines, each ending in `// loadscreen-mod`:

   `crates\victory-gpu\src\lib.rs`:
   ```rust
   mod texmod; // loadscreen-mod
   ```

   `crates\victory-gpu\src\texture.rs`, inside `fn detile`. The first line goes before the
   subresource loop:
   ```rust
   let mut loadscreen_rep: Option<crate::texmod::Rep> = None; // loadscreen-mod
   ```
   The second goes inside the loop, right after the "texture not detiled" check:
   ```rust
   crate::texmod::hook(&mut loadscreen_rep, mip, slice, linear, pitch, f.Width, f.Height, f.Format.0 as u32); // loadscreen-mod
   ```

You can run it again at any time, for example after updating the mod: it removes its old
lines first, so you never get duplicates. Line endings (CRLF or LF) are kept as they were.

Then rebuild VIctory:

```powershell
cargo build --release --locked -p victory
```

### After pulling a new VIctory version

`git pull` in your VIctory folder may conflict with the three added lines, or overwrite them.
The easiest way is:

```powershell
.\install.ps1 -Victory D:\path\to\VIctory -Uninstall
git -C D:\path\to\VIctory pull
.\install.ps1 -Victory D:\path\to\VIctory
```

Then rebuild.

### By hand

If you'd rather not run a script: copy `texmod.rs` and add the three lines above yourself. The
loop variables in `detile` (`mip`, `slice`, `linear`, `pitch`, `f`) are the same in every fork.

---

## Where the pictures go

The mod looks for a folder named **`loadscreens`** in this order:

1. the folder named by `VICTORY_LOADSCREENS`, if that variable is set;
2. next to `victory.exe`, then up to four folders above it.

So with the normal build output (`<VIctory>\target\release\victory.exe`), the folder
**`<VIctory>\loadscreens`** is found automatically.

```
VIctory\
├── Cargo.toml
├── crates\
├── target\release\victory.exe
└── loadscreens\
    ├── bridge_character.png
    ├── hangar_character.png
    ├── motel_sky.png
    └── names.txt          (optional)
```

The folder is read once, when the game starts. After adding or changing pictures, restart the
game. You don't need to rebuild.

A file is matched by its name, without the extension. Case doesn't matter. A file can be named:

- after a layer: `bridge_character.png` (see the table below);
- after a texture hash: `3bc89033ae224d8d.png`, or the name of a dumped file such as
  `3bc89033ae224d8d_2048x1024_bc7.png`. Only the first 16 hex digits count.
- after a name you defined in `names.txt` (see [Finding other layers](#finding-other-layers)).

If there is a `.png` and a `.dds` with the same name, the PNG is used. Files with names the mod
doesn't know are reported in the log and ignored.

---

## Picture rules

| | |
|---|---|
| **Format** | PNG, **not interlaced**. RGBA, RGB, greyscale, grey + alpha and palette PNGs (including palette transparency) at any bit depth all work. 16-bit PNGs are reduced to 8 bits. |
| **Transparency** | Make everything transparent that should show the layers behind it. A layer that is fully opaque covers the whole screen behind it. |
| **Exact size** | A picture with exactly the layer's size (from the table) is used as it is, pixel for pixel. Use this when you want full control over placement. |
| **Any other size** | The picture is cropped to its non-transparent part. It is then scaled so its height matches the height of the original layer's visible part, but never wider than the layer. Finally it is bottom-aligned and centred on where the original was. So a standing person replaces a standing person at the same spot and the same height. |
| **DDS** | A `.dds` file is used without any conversion. It must have the layer's exact size and format (BC7, DXGI 98). Any mip levels it has are used; missing ones keep the original's. |

Fully transparent pixels are stored as black. This avoids coloured fringes on the edges of
cut-outs.

---

## Layer names and specs

Every loading screen is made of several layers stacked on top of each other: a sky at the back,
then the background, then props, then the character in front. You can replace any one of them,
or all of them.

Every layer is **BC7_UNORM (DXGI 98), with alpha**. Name your file `<name>.png`.

| Screen | Name | Size (W×H) | What it is | Visible part of the original | Hash |
|---|---|---|---|---|---|
| **Motel** | `motel_character` | 512×1024 | Woman standing by the car | 43% | `e5ba16d8092fac06` |
| | `motel_car` | 512×1024 | Open car boot next to her | 41% | `ca8bde59d9507a3b` |
| | `motel_background` | 2048×1024 | Palm tree, motel and parked cars | 29% | `26f4304afeeff98b` |
| | `motel_sky` | 2048×1024 | Sky gradient behind it all | 72% | `ebcc7502f1d32cdc` |
| **Stilt house** | `stilthouse_character` | 512×1024 | Man leaning on the car | 50% | `edb8104ce56463f1` |
| | `stilthouse_car` | 1024×1024 | Blue car he leans on | 44% | `a9dc5d12e58e4d85` |
| | `stilthouse_tree` | 1024×1024 | Tree on the right | 26% | `e4ffdf62051d4bd8` |
| | `stilthouse_background` | 2048×1024 | Stilt house and beach | 29% | `895ef05c652128fe` |
| | `stilthouse_palms` | 2048×1024 | Small palm silhouettes and ground strip | 2% | `f97deccc14569051` |
| | `stilthouse_sky` | 2048×512 | Sky | 53% | `2cfb9658b61738ad` |
| **Bridge** | `bridge_character` | 2048×1024 | Man sitting on a boat | 45% | `3bc89033ae224d8d` |
| | `bridge_background` | 2048×1024 | Bridge and mangroves | 23% | `41d30a9353952e26` |
| | `bridge_water` | 2048×1024 | Water highlights | 11% | `12d29af9c4db8232` |
| | `bridge_sky` | 2048×1024 | Sky gradient | 54% | `0d072d2413c5cbbb` |
| | `bridge_horizon` | 2048×512 | Horizon band | 66% | `42cbc6d40f114aab` |
| **Hangar** | `hangar_character` | 2048×1024 | Man at the map table (the table is part of this layer) | 35% | `509033fd4a6a1ff9` |
| | `hangar_background` | 2048×1024 | Hangar interior | 56% | `10d9ce4b90fb4c3c` |
| | `hangar_doorway` | 1024×512 | View through the hangar door | 13% | `4b497488cbcc664d` |
| **Pier** | `pier_character` | 512×1024 | Man standing on the pier | 45% | `1882230b03db0f11` |
| | `pier_seaplane` | 1024×512 | Seaplane | 30% | `7c64811cc175ecea` |
| | `pier_background` | 2048×1024 | Pier house and water | 40% | `56c05bbf02c06a69` |
| | `pier_horizon` | 2048×512 | Sky band | 70% | `3c92fee89b839f2f` |

"Visible part" is how much of the original layer is non-transparent. A low number means the
layer is mostly a cut-out, so most of the canvas is see-through.

The hashes are for the game build of November 2026.

The game picks the loading screens in a random order, so not every screen appears on every
boot. To see all of yours, boot a few times or wait through a long load.

**Not covered yet:** the intro splash art and a few other images that appear before the
loading screens. They aren't named because it wasn't confirmed which screen they belong to.
You can still replace them by hash (see [Finding other layers](#finding-other-layers)).

---

## Making good pictures

- **Characters (512×1024):** use a tall cut-out of a person, about 1:2, with a transparent
  background. Any size works; it's scaled to fit. Feet at the bottom of the picture land on the
  original character's feet.
- **Characters (2048×1024, bridge and hangar):** these layers are full-width, so a wider picture
  (a person with a prop, a group) fits too. On the hangar screen the map table is part of the
  character layer. If your picture has no table, the table disappears.
- **Skies and backgrounds:** these are mostly opaque. For a full replacement, use the exact size
  and fill it completely. If you leave parts transparent, the layer behind shows through there,
  or black if nothing is behind it.
- **Removing a layer:** a fully transparent PNG at the exact size hides that layer.
- **Editing the original:** to retouch a layer instead of replacing it, dump it first (see
  [Finding other layers](#finding-other-layers)). Open the DDS in an editor that reads BC7, such
  as Paint.NET, GIMP 2.10+ or Photoshop with the Intel plugin. Edit it, then save it as PNG at the
  same size.
- **Saving PNGs:** turn off "interlaced" / "progressive" in the export dialog. Everything else
  (bit depth, colour type, compression level) is fine.
- **Colours:** pictures are used as sRGB, the same as the originals. BC7 is lossy, but very close
  to the source at these sizes.

---

## Checking that it worked

VIctory writes its log to `%LOCALAPPDATA%\victory\logs`. Look for these lines:

| Log line | Meaning |
|---|---|
| `loading-screen mod on  folder=... layers=[...]` | The mod found your folder and these files, at startup. If this line is missing, the folder wasn't found. |
| `loading-screen layer replaced  layer=... levels=12 ms=95` | A layer was swapped. It appears the first time that screen is shown. |
| `loading-screen picture not used  layer=... e=...` | The file matched a layer but couldn't be used. `e` says why, for example `interlaced PNG`. |
| `loading-screen mod: no layer of that name  file=...` | A file in the folder doesn't match any name or hash. Check the spelling. |

Each conversion takes about 0.1 seconds, once per layer per run.

---

## Settings (environment variables)

All of them are optional.

| Variable | Default | Effect |
|---|---|---|
| `VICTORY_LOADSCREENS` | not set | Folder to read pictures from, instead of finding `loadscreens` automatically. `0` or empty turns the mod off. |
| `VICTORY_TEX_REPLACE` | not set | An older name for `VICTORY_LOADSCREENS`. It is used only when `VICTORY_LOADSCREENS` is not set. |
| `VICTORY_TEX_DUMP` | not set | Folder to dump textures into (see below). The folder is created if needed. |
| `VICTORY_TEX_DUMP_MIN` | `256` | Smallest width or height to dump, in texels. |

Example (PowerShell, for one run):

```powershell
$env:VICTORY_LOADSCREENS = 'D:\my\loadscreen-pack'
.\target\release\victory.exe <your usual arguments>
```

---

## Finding other layers

The names above point to hashes of the texture data. To find a hash for a layer that isn't
listed, or to update the list after a game update, dump the textures:

```powershell
$env:VICTORY_TEX_DUMP = 'D:\dump'
.\target\release\victory.exe <your usual arguments>
```

Every texture of at least 256 texels on its shortest side is written once, as
`<hash>_<width>x<height>_<format>.dds`. Let the loading screens play, close the game, and look
through the folder: Paint.NET, GIMP or Windows' own DDS thumbnails show them. A single run
usually dumps a few hundred files, so set `VICTORY_TEX_DUMP_MIN=512` to cut that down.

Dumped files are the game's own artwork. Keep them on your own computer: don't upload or share
them.

To use a dumped layer, do one of these:

- name your picture after the hash: `0123456789abcdef.png`, or keep the dump's file name and
  just change the extension;
- or give it a name in `loadscreens\names.txt` and use that name:

  ```
  # name = hash      (lines starting with # are comments)
  intro_splash_1 = 0123456789abcdef
  ```

  Then save your picture as `intro_splash_1.png`.

Names in `names.txt` can also override built-in names. That's how to fix the list after a game
update without rebuilding.

The dump and replacement work for any texture, not just loading screens. PNG conversion,
however, only supports BC7, RGBA8 and BGRA8 layers. For other formats (BC1, BC3, ...), supply a
`.dds` of the exact format.

---

## How it works

1. When VIctory uploads a texture, `Staging::detile` turns the console's tiled layout into
   ordinary rows, one mip level at a time. The mod's hook runs right after each level is
   detiled.
2. For level 0, the mod hashes the level's rows with 64-bit FNV-1a. Row padding is left out of
   the hash, so it doesn't depend on the fork or the GPU. The hash is looked up in the list of
   pictures from `loadscreens`.
3. On the first match, the picture is loaded:
   - PNG files are decoded with the mod's own decoder and inflate, so no image crates are needed.
   - If the size differs, the picture is cropped to its own alpha, then scaled and placed over
     the original layer's visible area.
   - A full mip chain is built with a 2×2 box filter.
   - Each level is compressed to BC7 (mode 6, with refined endpoints).
   - The result is cached for the rest of the run.
4. The level's data is overwritten in the staging buffer before it goes to the GPU. The same
   happens for each smaller mip that follows, so the game samples your picture at every
   distance.

Nothing is written to disk, and the game package isn't read or changed by the mod. Textures
that don't match cost one hash per upload, which takes microseconds.

---

## Troubleshooting

| Problem | What to check |
|---|---|
| No `loading-screen mod on` line in the log | The folder wasn't found. Is it named exactly `loadscreens`, next to `Cargo.toml` (or next to `victory.exe`)? Is the build you're running one you rebuilt after installing? Or set `VICTORY_LOADSCREENS` to the full path. |
| `mod on`, but a screen still shows the original | That screen may not have appeared in this run, or it appeared before the file was there. Screens are random, and the folder is read only at startup. Is there a `layer replaced` line for it? |
| `no layer of that name` | Typo in the file name, or a hash that isn't 16 hex digits. |
| `interlaced PNG` | Re-save the picture with interlacing off. |
| `the layer is bc1: give a .dds...` | That texture isn't BC7/RGBA8. Make a `.dds` in its format, or pick the right layer. |
| `size WxH, the layer is ...` (DDS) | A DDS must have the exact size. Use a PNG to get automatic fitting. |
| Picture is too small or in the wrong place | Automatic fitting follows the original's visible area. For full control, make the picture exactly the layer's size and place it yourself. |
| Dark or coloured edges around a cut-out | Make the edges' alpha clean: no semi-transparent coloured halo. Pixels with alpha 0 are blacked out automatically. |
| Installer: `could not find the subresource loop` | This fork's `detile` is too different. Open an issue with the fork's name. |
| Installer: `already calls crate::texmod without the tag` | An older, hand-made version of the mod is in the file. Restore it with `git checkout crates/victory-gpu/src/texture.rs` and run the installer again. |
| Build error after a VIctory update | Run `-Uninstall`, update, install again. If it persists, open an issue with the error. |

---

## Uninstalling

```powershell
.\install.ps1 -Victory D:\path\to\VIctory -Uninstall
```

This removes every line ending in `// loadscreen-mod` and deletes `texmod.rs`. Rebuild
afterwards. Your `loadscreens` folder isn't touched.

To turn the mod off without uninstalling, set `VICTORY_LOADSCREENS=0`, or rename the folder.

---

## FAQ

**Does it slow the game down?**
No noticeable effect. Each upload costs one hash. Each replaced layer costs about 0.1 s once,
during a loading screen.

**Does it change the game files or my save?**
No. Everything happens in memory, in VIctory's copy of the texture. Delete the folder and the
originals are back.

**Do I need to rebuild after changing pictures?**
No, just restart the game. You only rebuild after installing, uninstalling or updating the mod.

**Can I use JPG, WebP or BMP?**
No, only PNG and DDS. Convert to PNG first. JPG has no transparency anyway.

**Can I share a pack of pictures?**
Yes, if they are pictures you have the rights to: share a zip of a `loadscreens` folder. Don't
include the original layers or edits of them: they are the game's artwork.

**Does it work with prebuilt VIctory releases?**
No. The mod is compiled into VIctory, so you need to build from source.

**Can it replace other textures, like in-game ones?**
The mechanism works for any texture, by hash. The names and the automatic fitting are made for
loading screens, though. For other textures, use exact-size pictures or a DDS in the texture's
format.

---

## Repository layout

| File | What it is |
|---|---|
| `texmod.rs` | The mod: layer list, folder scan, hook, PNG decoder, inflate, BC7 encoder, DDS reader and writer. |
| `install.ps1` | Installs into or uninstalls from a VIctory source tree. |
| `loadscreens/names.txt` | Example `names.txt` with comments. |
| `LICENSE` | GPL-3.0. |

---

## Contributing

Contributions are welcome, especially: Claude Code

- names for layers that aren't in the table yet (intro splash art, other screens): open an issue
  with the hash, the size and a description of what it shows;
- reports of forks the installer doesn't work with;
- updated hashes after game updates.

Describe layers in words only. Don't attach dumped textures, screenshots of the game, or any
other game files to issues or pull requests: they will be deleted.

Requests for game files, keys or download links are closed without reply.

---

## Legal

- **No game content.** This repository contains no game code, no textures, no other assets, no
  keys and no decryption tools. It isn't a way to get the game.
- **No piracy.** The mod only works with a copy of the game you own and obtained legally. Don't
  ask for help obtaining the game, here or anywhere else.
- **What is here instead.** The layer names (`motel_sky`, `pier_character`, ...) and the short
  descriptions are our own. The 16-digit numbers are hashes: checksums computed from the texture
  data. They can't be turned back into a picture, and they contain no part of it.
- **Your pictures, your responsibility.** Only use and share pictures you have the right to use.
  Dumped textures (`VICTORY_TEX_DUMP`) are for your own use on your own copy: don't publish
  them.
- **Trademarks.** All trademarks belong to their owners. This is an unofficial fan project. It
  isn't affiliated with, endorsed by or sponsored by the game's publisher or developer, or by
  the VIctory authors.
- **Takedowns.** If you are a rights holder and think something here infringes your rights,
  please open an issue. It will be looked at and removed if appropriate.

---

## License

GPL-3.0-or-later, like VIctory, which the mod is compiled into. See [LICENSE](LICENSE).

This is a fan project. It isn't affiliated with the game's publisher or with the VIctory
authors. It contains no game assets.
