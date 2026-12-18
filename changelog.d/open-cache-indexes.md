- **The open of a project folder in steps**: with `OPENECRAFT_CACHE_LOG` set, every open
  of a project folder prints how long each of its steps took (listing, reading, decoding,
  normalising). The cache in `.cache/` also keeps what preparing a project for editing
  derives from its files, for later opens to take; a cache of an earlier version is
  written anew at the next open.
