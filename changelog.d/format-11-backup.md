- **Question before file format 11:** when a project from OpenECraft 0.1.6 or older first has to
  be saved in file format 11 (connection numbers, planned connections, further placements or
  auxiliary functions of a device), the editor asks first and keeps the original beside it as
  `<name>.format<N>.bak`. Cancel writes nothing and leaves the project unsaved. In the browser,
  where no copy can be kept, the question says so. On the command line and over MCP such a project
  is written only with `upgrade`, which `--project` and `run_script` now take too.
