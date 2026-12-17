- **Library revision lines:** a change of a project folder that adds, changes, renames or
  removes a library item now appends a line to the folder's `history/`: the item's ID, key,
  new hash and the hash it replaced, with the time, the author, the front end (editor,
  editor assistant, command line, MCP) and the command. Each working copy writes files of its
  own, so git merges of `history/` never conflict; the item files stay as they are, and older
  versions open the folder as before ([#626](https://github.com/nilres/OpenECraft/issues/626)).
