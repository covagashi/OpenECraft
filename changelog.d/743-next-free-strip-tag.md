- **New terminal strips:** a terminal placed without a strip placed or selected before starts
  a new strip at the next free tag (`-X2` when `-X1` exists) with number 1, instead of
  adding to `-X1`; the tag follows the device tag format of the project, so a positional
  format gives `-X01.2`. The command `place_symbol` without a tag does the same (#743).
