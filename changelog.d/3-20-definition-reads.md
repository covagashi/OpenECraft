- **Report definitions keep their table:** a report definition without a code step declares
  what it reads (the pages, the rest of the project, the project information and the part of
  the analysis its root takes), so its table is kept until that or the definition changes,
  instead of being computed again for every analysis; plugins tell such reports by
  `Report::key` (roadmap 3.20). A definition and the device list that show a setting of this
  computer follow a change of it.
