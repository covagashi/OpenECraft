- **Code steps declare their reads:** a code step of a report definition can declare what it
  reads (`Registry::report_step_reads`, `reads` of a step in `report_steps` of an external
  plugin), so a definition that names it keeps its table until those areas, its own or the
  definition change, instead of being computed again for every analysis; `list_report_steps`
  shows the areas (roadmap 3.20). A table that failed is asked for again by the next
  analysis, and a plugin that takes its time no longer holds up the other tables.
