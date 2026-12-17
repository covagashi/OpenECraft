- **Connection keys:** `list_connections` gives each connection a `key`, its two
  connection points sorted (`<symbol id>:<pin>-<symbol id>:<pin>`), which stays when the
  ends are exchanged, a device is renamed or moved or the project is saved and opened again,
  and changes when an end is reconnected. Plugins and scripts name a connection as the object
  `connection:<key>`.
