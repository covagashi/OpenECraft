- **EPLAN project export: cables:** the cable definition lines of an `.epj` export are imported:
  a `SPECIAL/4` function with a line across wires becomes a cable definition, so the wires it
  crosses become the cores of its cable, which its designation names (`-W1`) and which takes the
  `=` and `+` texts of the structure box its line lies in; a cable drawn on a further page keeps
  the cores of the first one and gets one for every wire it has left; a connection definition point
  on the line names its core by the number or colour of the export; the cable takes its part,
  cross-section and spare cores from the export; a line without a length stays
  a connection marker; potentials and the panel layout follow in later steps (#403).
- **EPLAN project export: wires at boxes:** the automatic connections reach the connection points
  on the outline of a box and inside it, as in EPLAN (#403).
- **EPLAN project export: object IDs:** the pages, placed functions and cable definition lines of
  an `.epj` export keep their EPLAN object IDs as foreign keys of the system `eplan` (#403).
