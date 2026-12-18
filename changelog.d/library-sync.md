- **Library sync that keeps newer items:** the command line and MCP tool `sync_library` takes
  the library items of another project folder or library folder into the project: an item
  newer in the source or new is taken, while one the project changed later, removed, or that
  changed on both sides is kept and reported with both dates (`dry_run` lists it all, `take`
  takes chosen items despite their case). The take records the source's revisions and one
  revision of `sync_library` in the history. The editor's MCP endpoint and AI assistant offer
  `library_history` and `sync_library` for a project folder.
