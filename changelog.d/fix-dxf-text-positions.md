
- **DXF and DWG in other CAD programs (#1023):** the hidden attributes of the symbols
  (`OEC_TAG`, `OEC_SYMBOL`) are on a layer of their own, `OEC_DATA`, that is switched
  off, so that programs that ignore the invisible mark do not draw them. Every text also
  has the position of its baseline, for programs that ignore the alignment of texts:
  device tags and connection point designations are no longer drawn too high there.
