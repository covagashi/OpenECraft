- **Contradicting definition points:** when two connection definition points of one
  connection give different values, as after joining two wires, the point nearer the
  source of the connection counts everywhere, and the new check *Definition points that
  contradict each other* (`conflicting_definition_points`, it replaces
  `connection_definitions`) reports the connection once. The wire properties show where
  the number and the values of the points come from. The MCP command `place_definition_point` with `line` 0, `from`
  and `to` plans a connection that is not drawn yet; `list_connections` lists it with the
  values of its point until the connection is drawn.
