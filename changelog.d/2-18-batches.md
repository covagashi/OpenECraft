- **Batches for scripts and agents:** the tool `batch` of the command line, the MCP server,
  the editor's MCP server and its AI assistant runs commands one after another as one change
  (`--steps '[{"command": "set_page", "args": {"page": "1", "description": "Power"}}, …]'`): one undo step, and
  the analysis, the report pages that follow the project and the files of a project folder
  are brought up to date once, after the last command, instead of after every one. When a
  command fails, the whole batch is taken back and the error names the step. Its steps
  are commands of the plugins, not tools of the session such as `undo` or `save_project`;
  allowing a batch in the editor allows the commands in it, not every later batch.
