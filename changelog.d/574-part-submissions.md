- **Suggestions of parts on the parts server:** signed-in users propose new parts
  (*Suggest a new part* above the parts list, `#submit`) and ask for the removal of
  parts whose licences are unclear (*Request removal* on a part or in the form,
  `#remove=<number>`). A new part states the licence or source of its data, which is kept
  with the part and shown, and passes automated checks (required fields, plausible values
  with their units, one spelling per manufacturer, the datasheet) when it is sent and again
  before it is approved; an administrator sees all of its data and approves or rejects the
  suggestions in the new *Administration › Submissions* tab: approving adds the part as
  the user who suggested it, approving a removal removes it with its older versions: the server keeps who removed it, when and
  why, and answers `410` for its history. The API answers
  `GET|POST /submissions`, `POST /submissions/{id}/approval` and
  `DELETE /submissions/{id}` (#574).
