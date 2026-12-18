- **External plugins without drawings:** a command, check, report, export or prompt of an
  external plugin that declares `"graphics": false` (in its entry of `describe`, or for the
  whole plugin in `plugin.json`) gets the project without the drawings of its pages, also
  those of revisions, baselines and pages parked by model options, so a project folder loads
  none for it; the pages a command answers with keep their drawings on disk (parked and
  snapshot pages too), a drawing such a command answers for a page it got without one is
  refused, and an old plugin's answer is compared by hash, so a command that changes one
  field of a page writes one page file. Plugins without the field get the whole project as
  before.
  A revision or baseline such a command renames, or one of two of the same name, keeps the
  drawings of its own pages.
