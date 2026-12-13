- **Report definitions over PCT loops:** a report definition can have the PCT loops of the
  analysis as its rows (`"root": "pct_loop"`, read as `name` or `loop.name`), with their name,
  description, function letters, measured variable, range, devices and status; each row leads
  to the first instrument of its loop, and the columns of the PCT loop list give its rows
  (roadmap 3.20). Older versions cannot read a project with such a definition.
