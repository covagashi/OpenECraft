- **External plugins without drawings:** a command, check, report, export or prompt of an
  external plugin that declares `"graphics": false` (in its entry of `describe`, or for the
  whole plugin in `plugin.json`) gets the project without the drawings of its pages, so a
  project folder loads none for it; the pages a command answers with keep their drawings on
  disk, and an old plugin's answer is compared by hash, so a command that changes one field
  of a page writes one page file. Plugins without the field get the whole project as before.
