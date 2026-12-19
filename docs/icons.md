# Icons

The default icons for what Liminal Installer builds, and the Studio's own. Every icon is an SVG master in `assets/icons/`; the PNGs and `.ico` files in `assets/icons/dist/` are rendered from them by `scripts/render-icons.sh` and committed. Nothing is drawn as a raster by hand, and nothing in `dist/` is edited by hand.

## The icons

| Icon | Master | For |
|---|---|---|
| Setup | `installer.svg`, `installer-small.svg` | A product's `SETUP.EXE` when the project names no icon of its own: Explorer, the title bar and the taskbar |
| Uninstall | `uninstaller.svg`, `uninstaller-small.svg` | The uninstaller, and the Add or Remove Programs entry when the product has no icon |
| Document | `document.svg`, `document-small.svg` | A readme or licence shortcut in the product's Start menu folder |
| Studio | `studio.svg` | The Studio's app icon; `apps/studio/src-tauri/icons/icon.png` is still a flat placeholder and nothing uses this yet |

The setup icon is an open box in the Afterglow orange with a lime arrow going in and the hero banner's glowing doorway on its front. The uninstall icon is the same box with a rose arrow coming out and its flaps lifted, so the two read as a pair and differ in colour as well as direction at 16 px. Every icon has a near-black outline (`#1a1410`) so it reads on light, dark and Afterglow backgrounds.

`installer-hero-sheet.svg` is a review sheet, not a master: it shows the rendered PNGs at 16, 32, 48 and 256 px on the Adwaita light, Adwaita dark and Afterglow Dusk grounds.

## Sizes and masters

A large master is drawn on a 256 unit canvas and gives 32, 48, 64, 128 and 256 px. Its straight edges sit on the 32 px grid (a stroke of 8 centred on a coordinate that is 4 more than a multiple of 8), so the 32 px image is crisp without a master of its own. A `-small.svg` master is 16 pixels placed by hand (`shape-rendering="crispEdges"`, one path per colour, at most 16 colours) and gives the 16 px image; the studio icon has none yet and its 16 px image is the large master scaled down.

## Files in `dist/`

- `<icon>-<size>.png` for each icon at 16, 32, 48, 64, 128 and 256 px: RGBA, no metadata.
- `installer.ico`, `uninstaller.ico` and `document.ico`, ten entries each, in this order:

| # | Size | Form | Who picks it |
|---|---|---|---|
| 1 | 32 | 4-bit BMP | Windows 3.x, and any reader that takes the first entry |
| 2, 3 | 16, 48 | 4-bit BMP | 16-colour displays |
| 4 to 6 | 16, 32, 48 | 8-bit BMP | Windows 95, 98, NT 4 and 2000 on 256-colour and high-colour displays |
| 7 to 9 | 16, 32, 48 | 32-bit BMP with alpha | Windows XP and later, ReactOS, and true-colour displays before XP |
| 10 | 256 | PNG | Windows Vista and later; older systems skip it |

- `installer-win31.ico` and `uninstaller-win31.ico`: one 32 by 32, 4-bit entry, the same bytes as entry 1 above.
- `MANIFEST`: the SHA-256 of every input and the `rsvg-convert` version that drew them.

The 4-bit entries use the standard Windows 16-colour palette. Nearest-colour mapping would turn the orange, the lime and the cream all into yellow, so `scripts/icons/build_icons.py` names by hand (`HINTS`) which of the 16 colours each master colour becomes, and each pixel takes the hint nearest it. The 8-bit entries use a palette of the image's own colours (median cut, black first) with no dithering. Every BMP entry has a 1-bit AND mask, transparent below alpha 128, and a pixel under the mask is black in the colour data, so a Windows that ignores alpha and draws mask then colour leaves the background as it was.

### The container

An `.ico` is a 6-byte header (reserved 0, type 1, entry count), one 16-byte directory entry per image (width and height, where 0 means 256; a colour count of 16 for 4-bit and 0 otherwise; reserved 0; planes 1; bits per pixel; byte count; offset from the file's start), then the images. A BMP image is a 40-byte `BITMAPINFOHEADER` whose height is doubled (colour rows and mask together), the palette for 4-bit and 8-bit as blue, green, red and a zero byte, the colour rows bottom up and the mask rows bottom up, every row padded to 4 bytes. A PNG image is a whole PNG file. `scripts/icons/icon_files.py` writes and reads it with the Python standard library only.

### In an executable

A Windows executable does not hold the `.ico` file as it is. Both an NE (Windows 3.1) and a PE (Windows 95 and later) executable split it into one `RT_ICON` resource per image (the image bytes, unchanged) and one `RT_GROUP_ICON` resource whose directory has the same fields as the file's but 14-byte entries ending in the `RT_ICON` id instead of an offset. The `-win31.ico` file carries only what Windows 3.1 shows; the NE packer or a resource compiler converts it the same way.

## Regenerating and checking

```sh
bash scripts/render-icons.sh                      # rewrite assets/icons/dist from the masters
bash scripts/render-icons.sh --sheets DIR         # also the contact sheet and each .ico's entries enlarged
bash scripts/render-icons.sh --check              # fail if dist is out of date
python3 -I -m unittest discover -s scripts/icons -p 'test_*.py'
```

The output is the same bytes on every run with the same inputs. `--check` first compares `MANIFEST` with the inputs, which fails whenever a master or the scripts changed without a render. When the local `rsvg-convert` is the version in `MANIFEST`, it also renders into a scratch folder and compares every file byte for byte; another version anti-aliases differently, so that comparison is skipped with a note rather than failing. The test parses each `.ico`, checks the entry list, decodes every entry, checks that the depths of one size share a mask and that the 4-bit entries use only the standard colours, and holds each full `.ico` to 64 KiB with its PNG entry under 32 KiB (the BMP entries are 25,064 bytes whatever the art).

Run with `rsvg-convert` (librsvg) and Python 3.10 or later; nothing else is needed.
