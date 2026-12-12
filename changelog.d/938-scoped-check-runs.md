- **Scoped check runs:** *Check part of the project* in the Messages pane checks the entire
  project again, and while the messages are of an earlier state (the check was cancelled or
  still runs) also this page, the selection or only the accepted messages, leaving the other
  messages as they were. The tool `check` (command line and MCP) takes the same scope
  (`pages`, `structure`, `device`, `ids`), `entire_project`, `completed_only` (lists the
  accepted messages of the scope no longer found as `resolved`) and a check `scheme` for this
  run only. A local check with an entry for some pages, such as *Readability of the pages*, is
  computed only for the pages of the scope; plugins give the entry with `check_pages` or
  `"pages": true` ([#938](https://github.com/nilres/OpenECraft/issues/938)).
