- **Conflicts of the operation journal decided per property:** when opening a project folder
  replays changes of its operation journal over files that changed meanwhile (a git pull,
  another program) and both changed the same property, the editor lists each conflict by
  object and property with the files' value and the journal's. Per row you keep the files'
  value or take the journal's (All, None); *Apply* takes the chosen ones as one step that can
  be undone, *Later* leaves them for *File › Project information › Conflicts of the operation
  journal*. Rows whose object is gone show why the journal's value cannot be taken. The
  command line and the MCP server list them with `replay_conflicts` and take the picked ones
  with `take_replayed`; `open_project` counts them.
  Several changes of the journal to one property are one row with the last value, and rows
  of one object can be taken together.
  The rows follow undo, redo and the language while the dialog is open, a row that cannot
  take the journal's value shows its whole value on hover beside the reason, and *Later*
  says that the conflicts wait only while the project stays open.
