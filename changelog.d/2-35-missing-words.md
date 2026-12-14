- **Missing words:** `missing_words` lists, for each target language of the project,
  the lines of the project texts that have no translation yet, each with the places it
  is used (page, symbol, device, …), from the command line, the MCP server and the
  Plugins tab. A text property can be marked *Translate the values* in its definition
  (`define_property --translate`): its values are then translated by the dictionary in
  output of another language and listed among the missing words.
