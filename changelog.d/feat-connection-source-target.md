- **Source and target of a connection:** a connection runs from its source to its
  target in the connection list, the production wire list and `list_connections`. The
  project option *Connections › Wire crossings… › Source and target of connections*
  chooses by placement (the default, as before) or by tag order (the end whose device
  tag with its structure identifiers comes first, whichever function was drawn first).
  A connection point of a placed function can preset source or target, which wins over
  the option, and *Exchange source and target* on a wire turns one connection round in
  one undo step; the terminations of each end stay at their connection point. Commands
  `exchange_connection_ends`, `set_connection_point_end` and `wire_settings --source_by`
  ([#918](https://github.com/nilres/OpenECraft/issues/918)).
