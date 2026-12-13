- **Unattended runs over several projects:** the tool `run_script` of the command line and
  the MCP server runs the same steps, commands and tools such as `check`, `export` and
  `save_project`, on a list of project files or all projects of a folder, one after the
  other, each in a session of its own. The steps come as `--steps` or from a script file
  (`--script`, JSON); `{project}` in a value is the file name of the project without its
  extension. The answer has a
  result and a log for each project (`--output` also writes the logs as files); a failed
  project stops the run, or with `--on_error continue` the run goes on, and the command
  line ends with a non-zero exit status.
