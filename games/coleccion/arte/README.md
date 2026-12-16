# Infinite Museum artwork

The collection loads the PNG sheets in [assets](../assets) directly. Count slots from
zero, left to right, in rows of four 128 × 128 pixel cells. Slot 15 holds a close-up
for the gallery and results screen. Keep its transparent margin for the selection
animation. The Electric Eel Attack uses three additional rows below the portrait.

| Game | Animation slots in playback order |
| --- | --- |
| Project Nutria | Run 1, 2 and flap 5, 11, 6, 12 |
| Magnet | Walk 0–3 and pull 6, 9 |
| The Electric Eel Attack | Run 0, 16, 1, 17. Swim 5, 6, 8, 9. Charged swim 7, 18, 19, 20 |
| Go Ball | Rotate ball 0 and saw 7. Highlight 6 |
| The Meaning of Christmas | Wrapping variants 0–3 and flames 4–7 |
| Super Happy Jump | Run 0, 9, 1, 10. Jump 2 and fall 3 |
| Keep It Up | Idle, watch, kick and stunned poses 0–3 |
| Retro Penalty | Striker 0–5 and goalkeeper 6–9 |
| One Button Prototype | Run 0, 11, 1, 12 and dragon 4, 13, 5, 14 |
| Neuro Battle | Pulse 0, 8, 9, 10 and virus 5, 6, 11, 12 |
| Da Car | Rider 2, 7, 8 and crash 3. Dust 4, 9 |

The nine cells in [materials.jpg](../assets/gallery/materials.jpg) follow the order
of the `Tile` enum in [comun.rs](../src/comun.rs). The renderer clips each repeated
texture to the visible part of the object.

The JSON files here describe the earlier prototypes. Running `tools/arte.py` writes
older four-row sheets over the current PNGs and omits the new portraits and poses.
After editing a sheet, run `cargo test -p coleccion sprite_sheets` to check that every
required slot has visible pixels.
