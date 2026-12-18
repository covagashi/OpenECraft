- **Wire numbers live on definition points:** numbering, typing a number for a
  connection and the MCP command `update_wire number=` write the number onto the
  connection definition points of the connection; a connection without one gets a point
  placed for its number, drawn only as the wire number and moved with its wire. Wires no
  longer carry a number: the wire numbers of an older project move onto such points when
  it is opened, and a number set by hand stays fixed. Hose numbers of process diagrams
  move the same way.
- **File format 11:** a project with connection numbers or planned connections is written in
  file format 11. OpenECraft 0.1.6 and older refuse to open it, instead of losing its
  numbers; a project without them keeps its format.
