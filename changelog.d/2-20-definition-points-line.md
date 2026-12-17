- **Definition points bound to their line:** a connection definition point stays on its
  piece of the wire when the wire is moved, stretched, bent, rerouted, split by an inserted
  symbol or joined with a wire in line, and a pasted or duplicated point stays on the copy
  of its wire. The new check *Definition points on no line* reports a point whose wire is
  gone, and the command `place_definition_point` places a point by its wire and the share
  of its length. Projects of older builds open with their points bound by their place.
