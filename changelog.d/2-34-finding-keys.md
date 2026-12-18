- **Finding keys:** a check message is accepted by its key, the check, the objects it is about
  and what tells it apart (by default its arguments); accepted messages of earlier versions
  keep their acceptance. External plugins may send `objects` and a `discriminator` with an
  issue, so that an accepted message stays accepted when its text changes.
