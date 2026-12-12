- **Scoped check runs:** *Check part of the project* in the Messages pane checks this page,
  the selection, only the accepted messages or the entire project again, and leaves the
  other messages as they are. The tool `check` (command line and MCP) takes the same
  scope (`pages`, `structure`, `device`, `ids`), `entire_project`, `completed_only` (lists
  the accepted messages no longer found as `resolved`) and a check `scheme` for this run
  only. A local check with an entry per page, such as *Readability of the pages*, is computed
  only for the pages of the scope; plugins get the entry with `check_pages` or
  `"pages": true` ([#938](https://github.com/nilres/OpenECraft/issues/938)).
