# ADR-0035: Storage providers as plugins

- Status: proposed
- Date: 2026-12-02
- Related tasks: TASK-0038 (spike), TASK-0037, TASK-0017
- Related ADRs: ADR-0008, ADR-0018, ADR-0019, ADR-0029, ADR-0034

## Context
A sync target (ADR-0034) keeps its sync file in some storage, reached through a `StorageProvider` (read, replace only if unchanged, create only if absent). Today there is one provider for a local or net-mounted path and one for an Android document (ADR-0029). Users will want OneDrive, Google Drive, Dropbox, Nextcloud, S3-compatible storage and others, and the user wants the main app to stay small and not to guess how many providers people will need. A person may also have two accounts of one provider (work and personal OneDrive): each is a sync target with its own sign-in.

The sync file is encrypted before any provider sees it (ADR-0018). A provider handles ciphertext and its own service's credentials only. It never gets the vault key. A bad provider can still destroy or withhold the file, or misuse its own token.

## Options considered
1. **Providers as modules chosen at build time** (cargo features). Simple and safe; users cannot add providers, and every wanted provider needs a release.
2. **Sandboxed plugin files (WebAssembly)**, run by the app. A plugin turns read/replace/create into one service's web calls. It can reach only the addresses it declares, and the app injects sign-in tokens, so a plugin never sees them. Works on PC and Android (an interpreter, no native code loading).
3. **Declarative descriptions** (addresses and sign-in type in data), run by one generic engine. Smallest to run, but real services (Drive's upload, S3 signing) do not fit a template.
4. **Native libraries loaded at run time.** Rejected: unsafe, and Google Play restricts downloading and running native code.

## Decision (proposed)
Option 2, staged, behind one provider interface that every provider uses, built in or not:
- The interface stays the one `StorageProvider` already has, plus a way to describe a provider (name, what settings and sign-in it needs, which addresses it uses), so a registry can list and create providers the same way.
- **The local and net-mounted file provider is built in** and registered through the same interface. It is not sandboxed, because it needs the operating system's file access and, on Android, document addresses (ADR-0029). Using the same interface keeps the sync core unaware of the difference.
- **Network providers are WebAssembly plugins** (OneDrive, Google Drive, Dropbox, Nextcloud/WebDAV, S3). The host offers a small, versioned set of abilities: web requests to declared addresses with the token added by the host, a generic OAuth sign-in service (browser, loopback or device code), and saved settings per target. Credentials live in the encrypted vault with the target's other provider settings.
- Our own first two plugins (OneDrive, Google Drive) are written against the interface, so its mistakes show before others depend on it. They ship inside the app.
- Plugins added by the user are shown with their hash and declared addresses before they are enabled. Official ones are signed with the key the user keeps offline; others carry a warning. A community plugin registers its own sign-in app with the service.
- The interface is versioned from the first release and kept small.
- **A spike (TASK-0038) comes first** and decides whether this holds: does a WebAssembly plugin run on Android and PC, what does it cost in size, can it do a conditional write, and does device-code sign-in work for personal OneDrive. If not, fall back to option 1 without changing the sync core.

## Consequences
+ The main app stays small; providers are added without a new app release; two accounts of one provider are two targets.
+ The sync core and the vault format do not change.
- The largest feature so far: a sandbox host, a sign-in service, a plugin store and its screens, then the plugins.
- Google Play's rules on downloaded code need checking before user-added plugins are offered in the Play build; bundled plugins are not affected.
- Stability promise: once released, the plugin interface can only grow.

## Spike findings (2026-12-02, TASK-0038)
- A 23 KB plugin (Rust compiled to WebAssembly) ran in the wasmi interpreter (version 2.0.5) and did a conditional replace through one host-provided web-request ability: the right version was accepted, a stale one was refused with 412.
- The host added the credential. The fake service received it; a scan of all of the plugin's memory did not contain it.
- Size of the interpreter: about 1.1 MB on Windows and about 1.3 MB on Android (aarch64), as stripped, size-optimised programs, against about 0.1 MB for an empty program. The release exe is now about 15 MB.
- Not shown: running on a phone, a real web request, and a real sign-in. Microsoft's device-code sign-in exists for public clients, with personal accounts on the `/consumers` endpoint. Whether the app-folder permission works for personal OneDrive through Graph, and whether Google's device flow allows the narrow Drive scopes, are **not confirmed** and need a real try.
