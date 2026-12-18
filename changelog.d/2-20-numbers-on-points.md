- **Numbers on definition points survive edits to the line:** the number of a connection
  is read from its connection definition point, so it stays when the wire is moved,
  stretched, rerouted, split by an inserted symbol (the other piece is a new connection
  without a number), joined again, reconnected at one end or when a symbol at its end
  is scaled. A new point shows only a number set by hand, so placing it
  for a colour leaves the automatic number free. Placing or changing a point
  no longer writes its number onto the wires (other numbers leave them), a number typed for
  the connection is the point's too, automatic numbers written over those set by hand take
  them off the points, and the check no longer reports points as not applied. Projects of
  older versions keep the numbers they show: a point that gives another number than its
  wire takes that one when the project is opened.
