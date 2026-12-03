# ADR-0040: Bytes after the declared end of a sync file are ignored

- Status: accepted (user, 2026-12-04: "repair the file and build the fix")
- Date: 2026-12-04
- Related tasks: TASK-0049, TASK-0030
- Related ADRs: ADR-0018, ADR-0019, ADR-0029

## Context
On a phone, OneDrive's document provider kept the old tail when the sync file was rewritten shorter, although the app asked for truncation. The file declared 15529 bytes and was 16553 long; the reader refused it as damaged, and the damaged copy reached the other device through the cloud. A public report describes the same behaviour (github.com/pekspro/CorruptFileDemo). The app cannot control how a provider writes.

## Decision
- The sync file ends where its header says (`153 + body length`). Anything after that is ignored when reading. A file shorter than that is refused as before, and the body is authenticated as before.
- The phone also truncates explicitly when writing, and reads the file back: it must start with what was written, or the write has failed.

## Options not taken
- Never write a shorter file (pad to the old length): needs the old length at every write and is the same tolerance on the reading side.
- Only truncate on writing: it depends on the provider honouring it, which is what failed.

## Consequences
+ The OneDrive fault no longer damages anything, on any device with this version.
- Older versions of the app still refuse such a file; every device needs the update.
- Extra bytes are not covered by the authentication. They are never read, so they cannot change anything; they could carry data nobody sees, in a file the writer already controls.
