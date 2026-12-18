- **Library revisions shown:** *Master data › Library items* lists every library item of the
  project with its hash, changed date and number of revisions, and the revisions of the
  selected item (date, author, front end, command, hash and previous hash); the command line
  and MCP tool `library_history` gives the same. Revisions are ordered by their chain of
  hashes, so a wrong clock on one computer cannot reorder them; an item changed outside the
  history (by an older version, a merge or by hand) is named, and `check` of a project folder
  warns of it and of history lines that cannot be read. The name set in *Settings ›
  General* and the command line option `--author` name the author of the revisions instead
  of the login name.
