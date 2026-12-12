- **Device tags by place:** new devices can get their tag from where they are placed, e.g.
  `-Q09.2B` for a breaker on page 9, column 2, row B (*Devices › Device tags…*, commands
  `device_tags` and `next_device_tag`). The format can differ per identifying letter, can pad
  the page with zeros (`{page:2}`), and a second device in the same place gets `.2`; contacts
  keep the tag of their device, and moving a device never renames it. Existing projects keep
  their letters and counter until the format is switched on.
- **Counters of automatic numbers:** the numbers given to new devices and cables are counted in
  the project, so a deleted device's number is not given again unless *Fill the gaps of deleted
  devices* is chosen; undo takes a number back, and every tag given automatically is marked in
  the history. Device numbering formats accept a least width too (`{page:2}`).
