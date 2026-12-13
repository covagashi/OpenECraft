- **Error codes and a log file for automation:** a command that fails names the kind of
  its error (`locked`, `name_conflict`, `not_found`, `refused`, `out_of_range`,
  `needs_upgrade`, `cancelled`, else `failed`): the command line ends with an exit status
  per kind, the MCP server gives the `code` in the structured content of the failed call,
  and plugins may send one with their error. `OPENECRAFT_LOG` writes failed commands and
  panics to a log file, `OPENECRAFT_TRACE` adds the traces of chosen modules
  ([#942](https://github.com/nilres/OpenECraft/issues/942)).
