- **Workspace management:** a saved workspace has a description and *View › Workspaces ›
  Manage workspaces…* copies it, exports it alone, deletes it or overwrites it from a
  built-in workspace as a template. *Export workspaces…* writes the saved workspaces to
  a file that *Import workspaces…* adds on another computer, a name in use getting a
  number. The editor's command line runs `workspace_open` and `workspace_save` (the
  former ids `saved_workspaces` and `save_workspace` of shortcuts and ribbon
  customisations still work), and the command line and the MCP server work on
  workspace files: `list_workspaces`, `workspace_save`, `copy_workspace`,
  `delete_workspace`, `import_workspaces`, `export_workspaces` and `workspace_open`, which
  hands a workspace to the editor to open at its next start
  ([#946](https://github.com/nilres/OpenECraft/issues/946)).
