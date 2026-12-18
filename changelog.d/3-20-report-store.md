- **Report definitions in the project:** `define_report` stores a report made of formats
  in the project, `list_report_definitions` lists them and `delete_report` deletes one;
  each is a report of its name in the Reports pane, the command line, report pages and
  report blocks. Plugins can offer reports that depend on the project, external ones
  with `report_source` and the request `list_reports` (roadmap 3.20).
