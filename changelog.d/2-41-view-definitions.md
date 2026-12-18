- **View definitions in the project:** `define_view` stores a navigator, tree or list of devices
  made of formats (a filter, levels by structure, type or a format, a sort order, columns and
  search inputs) in the project, and `delete_view` deletes one; `list_views` lists the views and
  `run_view` shows one group at a time, limited by a search text or a work area. The devices by
  structure and by type are built in, and plugins can bring views, external ones with `views`. The
  navigators of the editor do not use the definitions yet (roadmap 2.41).
- **Newer project format:** a project folder saved by this version has layout 15 and an `.oecz`
  archive of it version 10; earlier versions of OpenECraft refuse them (roadmap 2.41).
