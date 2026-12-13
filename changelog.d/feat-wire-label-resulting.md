- **Placed wire labels with the resulting colour and cross-section:** a `Color` label
  shows the colour the wire is made with, the `resulting_color` of `get_page` and the
  wire list: the wire's own, else one set on another wire of its run, else a cable
  core's, else its potential's, else the wire defaults (PE never takes the default
  colour, and a defined potential without a colour does not fall back to the
  defaults). So a wire that takes its colour from its potential is labelled too. The
  new kind `CrossSection` shows the resulting cross-section the same way, in the
  editor's placed wire labels and through `update_wire` `labels`; plugins see it as
  the project feature `wire_cross_section_labels`. Builds up to 0.1.5 cannot open a
  project with a cross-section wire label; later unknown label kinds load and draw
  nothing (#888).
