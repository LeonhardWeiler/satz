# Working together

Shared projects go through `relay/`, a server of its own beside the site under `/live/<id>`.
It knows neither Loro nor the content: it keeps a numbered log of encrypted blobs per project
and passes new ones on.

- **The link is the secret.** Id, key and write secret derive from it in the browser. The relay
  gets the id and, from whoever may edit, the write secret, of which it stores the hash. So it
  can refuse a viewer's writes, but it cannot read or check what an editor writes.
- **The link to view holds the key but not the write secret**, which derives from the link to edit
  only. `Editor.apply` refuses the commands of a viewer; what a changed client sends, the relay does.
- **Presence is not stored.** Pointer, selection, caret and name are encrypted like an update and
  only passed on. They go out while someone else is there; a newcomer's first one is answered at once.
- **Fonts are lent.** The document's `fonts` map holds the added fonts a shared project uses.
  They leave the engine with the project and are stripped when a file is saved, because
  a licence that lets someone work with a font seldom lets them pass it on.
- **Clients compact.** Only they can read the log, so one of them sends a snapshot that covers
  the log up to a number. What came after that number stays.
- **A reader behind the snapshot gets the snapshot**, and one ahead of the log gets everything:
  the relay lost data, and the clients fill it up again.
- **A deleted project stays deleted.** A client creates a project only when it is shared, never
  on a reconnect.
- A project nobody opened for 90 days is deleted.

The first frame a client sends or stores is a snapshot, because a document opened from a `.satz`
has no history to send as updates. Every update carries the file's name in its encrypted part.
A client sends only its own edits: what it lays out after someone else's edit waits until it
edits itself, or browsers that measure a text differently would answer each other forever.
