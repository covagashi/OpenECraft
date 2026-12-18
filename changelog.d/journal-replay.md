- **Nothing lost when the program is ended:** a project folder opened after the editor
  was ended before its changes reached the files (a crash, a power cut, a killed process)
  gets them back from its operation journal, also in a command line run. Where git or
  another program changed the files meanwhile, changes of different properties are
  merged; where both changed the same property the files keep their value and a note
  says how many changes of the journal conflict. Changes of an editor that has the folder
  open right now are left to it.
