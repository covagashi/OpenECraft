- **More tools for AI agents in the editor:** the built-in *AI assistant* and an agent
  working on the open project through the editor's MCP server can now take back and
  bring again their own steps (`undo`, `redo`, in the editor's history; a step of the
  user or an edit still open is left alone), assign parts (`assign_part`, from the project and the built-in catalog),
  read the tables (`table_get`), read and change the project properties (`project_info`,
  `set_project_info`) and put the project logo into a title block
  (`add_title_block_image`); each change shows at once and is one undo step. The
  editor reads and writes no files for agents. The tools
  of the headless server the editor leaves out (opening and saving files, the parts
  server, Autodesk Vault) are named by `find_tools` and `describe_tool` with why,
  instead of "unknown tool" (#890).
