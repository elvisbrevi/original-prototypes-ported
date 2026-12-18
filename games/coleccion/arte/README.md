# Infinite Museum artwork

The collection loads the PNG sheets in [assets](../assets) directly. Count slots from
zero, left to right, in rows of four 128 × 128 pixel cells. Slot 15 holds a close-up
for the gallery and results screen. Keep its transparent margin for the selection
animation. The Electric Eel Attack uses three additional rows below the portrait.

| Game | Animation slots in playback order |
| --- | --- |
| Project Nutria | Run 1, 2 and flap 5, 11, 6, 12 |
| Magnet | Run 0–3, idle 4, balance 11, jump 12, 5, 13, land 14, aim 28, hang 29–30, pull 31 |
| The Electric Eel Attack | Run 0, 16, 1, 17. Swim 5, 6, 8, 9. Charged swim 7, 18, 19, 20 |
| Go Ball | Rotate ball 0 and saw 7. Highlight 6 |
| The Meaning of Christmas | Wrapping variants 0–3 and flames 4–7 |
| Super Happy Jump | Run 0, 9, 1, 10. Jump 2, fall 3, and cactus cap, stem and inverted cap 11–13 |
| Keep It Up | Idle, watch, kick and stunned poses 0–3 |
| Retro Penalty | Striker 0–5 and goalkeeper 6–9 |
| One Button Prototype | Run 0, 11, 1, 12 and dragon 4, 13, 5, 14 |
| Neuro Battle | Pulse 0, 8, 9, 10 and virus 5, 6, 11, 12 |
| Da Car | Rider 2, 7, 8 and crash 3. Dust 4, 9 |

The renderer adds a cream outline to the gameplay poses listed in each game's
`outlined` field. Keep the gallery portrait in slot 15 out of that list.

In [Magnet](../assets/iman.png), keep grounded poses aligned to sole row 124.
Below the fourth row of sprites, six 512 × 64 strips start at y = 512. In order,
they hold turf, sandstone, a fixed beam, a magnetic lift, a factory deck and
a wall panel. The renderer repeats each strip across the platform width.
Keep the last row of poses at y = 896, directly below these strips.

[parallax.png](../assets/gallery/parallax.png) contains six transparent bands of
mesas, sand, hills, forest, pines and machinery. [Scenery](../src/ui/scenery.rs)
mirrors adjacent bands and moves them with the camera. Keep distant bands lighter
and slower than the terrain players can land on.

The eleven [display fonts](../assets/display) share an original set of capital
letters and numbers. Each game's font has its own stroke, angle and proportions.
To rebuild them, install fonttools and Shapely 2 and run
`python3 tools/display_fonts.py` from the repository root.

The left 627 × 627 pixels of [ledges.jpg](../assets/gallery/ledges.jpg) hold six
horizontal strips. From top to bottom they are clover, basalt, planks, riverbank,
inlaid stone and electrical conduits. `Ledge::source` selects the repeat boundaries.
The 314 × 627 panel on the right is the power station in The Electric Eel Attack.

The nine cells in [materials.jpg](../assets/gallery/materials.jpg) follow the order
of the `Tile` enum in [comun.rs](../src/comun.rs). Slots 1, 2 and 4 are retired. The renderer clips each repeated
texture to the visible part of the object.

The JSON files here describe the earlier prototypes. Running `tools/arte.py` writes
older four-row sheets over the current PNGs and omits the new portraits and poses.
After editing a sheet, run `cargo test -p coleccion sprite_sheets` to check that every
required slot has visible pixels.
