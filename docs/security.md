# Security

What MOTH protects, how, and where that ends. Reviewed for version 0.8.0.

## What is trusted

| | Trusted | Kept in check by |
|---|---|---|
| The user, and programs they run in the terminal | Yes | Nothing: a terminal can do what the user can |
| MOTH's backend | Yes | |
| MOTH's window | Partly | A fixed list of commands. It cannot name a program or shell to run |
| Themes | No | They are only colours, fonts and numbers, and each is checked |
| Addons | No | A process of their own, without files, network or programs. Each request is checked against what the user allows at that moment |
| Directories and servers | No | Signatures. HTTPS alone is not enough to be believed |

## What was checked

- **Commands.** Each one the window can call is declared and allowed by name. Names that become files are checked, and none of them can lead out of its folder.
- **The page.** The content security policy allows no outside scripts, connections or frames. Nothing turns text into markup or code. Developer tools are not in the released program.
- **Packages.** Zip files have limits on their size, and no file is written outside the addon's folder. Links in them are never followed.
- **Images** (added in 0.9.0). They are read by libraries written in Rust, inside MOTH itself. Images over 512 MB in memory are refused, and a damaged one only gives an error. Copies go only in folders the user chose, and never replace a file.
- **Downloads.** HTTPS only, also after a redirect, and only after a press of a button. They have limits on size and time, and send no cookies or names.
- **Updates.** A list signed with another key, a changed installer and an older version are all refused. The smoke test tries the first two for real.
- **Libraries.** `cargo audit` and `npm audit` know of no holes in them. One library is no longer maintained (`paste`) and one version was withdrawn by its author (`field-offset`). Tauri and the audio library bring them, and there is no newer choice yet.
- **Building.** Versions are exact. The steps on GitHub are pinned to a commit, can only read the repository, and only the one that makes a draft release can write. No key is stored there.

## Known limits

- **An addon's process is not locked in by the system.** It runs as the user, and is held only by its script engine, QuickJS. A hole in that could let a hostile addon out. Only install addons from people you trust.
- **Installers have no certificate** that Windows knows, so Windows warns about them. The first installation is only as safe as the place you got it from. Updates are checked with the project's key.
- **A server can hide a new version** by keeping an old list. MOTH then says that you have the newest one.
- **Nothing in MOTH's folders is encrypted.** Any program you run can read and change them, including its list of allowed permissions.
- **Whoever has the project's key can sign updates and official addons.** There is no way to withdraw it, other than a new version of MOTH with another key.
