- **The parts of a device in formats:** the set `device_parts` gives a part per part
  reference of a device (`map(device_parts, part.number)`) with the `quantity` entered at it
  (`sum(device_parts.quantity)`), and a report definition can list a row per part with
  `each` (roadmap 3.20).
