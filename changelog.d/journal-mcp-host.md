- **An MCP server hosts its project folder:** an MCP server (`openecraft-cli mcp`) that
  opens a project folder no other program has open keeps an operation journal of its own,
  as the editor does: every change of the agent is safe at once, and the files are written
  after a short pause, when another program asks and when the server ends. Between the
  tool calls it answers the other programs: a command line run or a second MCP server
  joins it, an editor that opens the folder shows the agent's changes at once, and the
  pre-commit hook's `fold_journal` reaches it. When the server ends or is killed, the
  editor takes over the folder without losing a change.
