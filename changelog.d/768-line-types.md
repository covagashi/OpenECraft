- **Line-type table:** a project defines its own line types beside the built-in solid,
  dashed, dash-dot, dotted and dash-dot-dot ones: a pattern of strokes, gaps and dots, a
  pattern length, a colour index (AutoCAD colour) for lines without a colour of their own
  and a projection (anew at every corner or continuous along the outline). Shapes and
  layers choose one, a shape with its own pattern length too, in the Layers pane and the
  shape properties or with the commands `list_line_types`, `set_line_type`,
  `remove_line_type`, `set_shape_line_type` and `set_layer_line_type`. The lines look the
  same on screen and in the PDF, SVG and DXF / DWG export; older projects read unchanged,
  and older versions draw a line of the table dashed (#768).
