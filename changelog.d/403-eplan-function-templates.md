- **EPLAN project export: function templates:** the parts of the project (`O117` records
  of an `.epj` export) are imported with their function templates: every `S99x5` record
  of a part becomes the function template the parts XML import reads from a part
  (#403).
- **Function templates with several connection points on a plug:** the import of an EPLAN parts
  XML or project export gives every connection point its plug (`X1.13 X1.14`), not only the
  first one (#403).
