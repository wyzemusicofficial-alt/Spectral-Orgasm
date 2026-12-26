# Glossary

Terms for ideas in the code. Product and feature names are in
`knowledge/01 - Product/Feature Inventory.md`.

- **Block snapshot:** the values read from the parameters once per audio block, already
  converted to the units the DSP uses. Held in `ProcessingValues`.
- **Preset library:** the preset folder as the user sees it: the sorted list of presets and the
  one that is selected. Held in `PresetLibrary`.
- **Band parameters:** everything that belongs to one frequency band (knobs, solo, bypass,
  envelope multipliers, comb). Borrowed as `BandParams`.
- **Pump:** the dip in level just after a transient, which makes the hit stand out without
  getting louder.
