- **Connection keys:** `list_connections` gives each connection a `key`, its two
  connection points sorted (`<symbol id>:<pin>-<symbol id>:<pin>`), which stays when the
  ends are exchanged, the pages reordered or the project saved and opened again, and
  changes when an end is reconnected. Plugins and scripts name a connection as the object
  `connection:<key>`.
