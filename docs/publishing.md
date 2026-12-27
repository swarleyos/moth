# Publishing addons

You can share an addon as a zip file, in a git repository, or through an addon directory. Nobody has to approve it, and MOTH does not need a directory to work. [Addons](addons.md) explains how to make one.

## The tool

`moth-addon` checks, signs and packs addons. `npm run app:build` puts it next to MOTH, in `src-tauri/target/release`.

| Command | What it does |
|---|---|
| `moth-addon new-key <file>` | Makes a signing key |
| `moth-addon check <addon>` | Checks a folder, a zip file or a git address, as MOTH would |
| `moth-addon sign <folder> <key file>` | Signs an addon by writing `signature.json` into its folder |
| `moth-addon pack <folder> [to folder]` | Makes `id-version.zip` |
| `moth-addon entry <address>` | Checks a published addon and prints its entry for a directory |
| `moth-addon check-directory <file>` | Checks a `directory.json` |
| `moth-addon prepare <folder> <name> <address> <key file>` | For a repository with an addon in each folder: signs them all and writes its `directory.json` |

## Signing

Signing is optional, except in a directory. It tells users that an update comes from the same author as the copy they have, and that nobody changed it on the way.

1. Make a key once: `moth-addon new-key my.key`. Keep it outside the addon's folder and repository.
2. If the addon is in git, put a file called `.gitattributes` in its folder with the line `* -text`. Otherwise git can change line endings, and the signature no longer fits.
3. Sign after every change, as the last step: `moth-addon sign my-addon my.key`.
4. Commit `signature.json` with the rest, or run `moth-addon pack my-addon`.

**Look after the key.** Whoever has it can publish updates that users' copies of MOTH trust as yours. The file is not encrypted. If you lose it, or somebody else gets it, make a new one and tell your users: MOTH will warn them that the next version is signed by somebody else. There is no way to cancel a key from afar.

### What MOTH does with it

| The new package | What happens to an installed addon |
|---|---|
| Signed with the same key | It stays on and keeps its permissions. New ones stay off until the user allows them |
| Signed with another key, or not signed, when the installed one is signed | MOTH warns, turns it off and takes its permissions away |
| The installed one is not signed, or its files were changed | It is turned off and loses its permissions |
| Its files are not the ones that were signed | MOTH refuses it |

MOTH always asks before it replaces an addon. A signature does not say who the author is, or that the addon is any good.

### The format

`signature.json` has `schema` (1), `key` and `signature`. The signature is Ed25519, over the line `MOTH addon signature 1` followed by one line for each other file in the package: its SHA-256 in lowercase hexadecimal, two spaces and its path. The lines are in the byte order of the paths, and each ends with a line feed. Files and folders whose names start with a dot are not part of a package.

## Addon directories

A directory is a git repository with a `directory.json` at the top:

```json
{
  "schema": 1,
  "name": "Example directory",
  "addons": [
    {
      "id": "hello",
      "name": "Hello",
      "author": "You",
      "description": "Says hello.",
      "version": "1.0.0",
      "permissions": ["notifications"],
      "address": "https://example.com/you/hello",
      "key": "64 hexadecimal digits"
    }
  ]
}
```

`moth-addon entry <address>` prints an entry. If the addon is in a folder of the repository, add it to the address: `https://example.com/you/addons#hello`.

Apart from the official addons, MOTH has no directory set. Users enter an address in **Settings › Network › Addon directory**. The directory's keepers cannot change your addon: MOTH only installs a package that is signed with the listed `key`, has the listed `id` and is not older than the listed `version`. They can list a different key, though, so users should choose a directory they trust.

### Privacy

MOTH downloads the whole list with git when the user presses a button, and searches it on the user's computer. So nobody learns what they search for or have installed. There are no statistics, ratings or accounts. The server that has the repository sees the user's IP address, as with any download.

### Getting an addon listed

Add your entry to the directory's `directory.json`, the way its keepers ask for, such as with a pull request. We suggest that directories ask for this:

- **It passes** `moth-addon check`, and it is signed.
- **The address is public**, and the source can be read. No minified or generated code without its source.
- **It asks only for permissions it needs**, and the README says why it needs each one.
- **The name, author and description are honest.** It does not look like another addon or claim to be from the MOTH project.
- **The ID is yours**, such as `yourname.hello`, and never changes.
- **It has a licence**, and works by keyboard alone.

Keepers should compare the key of every update with the listed one. A new key needs an explanation from the author through another way of reaching them.

## Official addons

MOTH itself contains no addons. It has [`src-tauri/official.json`](../src-tauri/official.json), with the address of the project's addon repository and the public keys it signs with. If the address is empty, MOTH does not show **Official addons**. The private key stays with whoever is responsible for MOTH, outside every repository.

To publish a change, in a copy of the addon repository:

1. Raise the `version` of each addon you changed.
2. Run `moth-addon prepare . "Official addons" https://github.com/swarleyos/moth-addons <key file>`. It signs every addon and writes `directory.json`.
3. Commit and push.

MOTH lists an addon there only if it is signed with one of the keys in `official.json`. So someone who gets into the repository, but does not have the key, cannot give users anything under the project's name.
