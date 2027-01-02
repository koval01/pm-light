# Package managers

Where PM Light can be installed from besides the [releases](https://github.com/koval01/pm-light/releases), and what
each place needs. All of them hand out the files of a release, built by CI, and check them by SHA-256.

| Place                  | What it takes                                   | State             |
| ---------------------- | ----------------------------------------------- | ----------------- |
| AUR, `pm-light-bin`    | a PKGBUILD around the `.deb`                    | not submitted yet |
| Arch, without the AUR  | the same PKGBUILD, a file of each release       | from 0.8.0 on     |
| FlatPark               | their own Flatpak around the `.deb`             | offered           |
| Homebrew, an own tap   | a cask around the macOS archive                 | offered           |
| Winget                 | three manifests around the Windows archive      | in review         |
| Microsoft Store        | an MSIX package, which the Store signs          | not submitted yet |

## Making the recipes

After a release, with its `SHA256SUMS` downloaded:

```bash
scripts/store-recipes.py v0.7.0 SHA256SUMS recipes
```

That writes the PKGBUILD, the cask and the manifests, with the version and the sums filled in. It sends nothing.
`scripts/check.sh` runs its self-test.

## Submitting

Each needs an account, and is a person's step:

- **AUR.** It takes no new accounts for now (December 2026). Copy `recipes/aur/pm-light-bin/PKGBUILD` into a clone of
  `ssh://aur@aur.archlinux.org/pm-light-bin.git`, run `makepkg --printsrcinfo > .SRCINFO`, commit both and push.
- **Arch, without the AUR.** `scripts/pack-release.sh` writes the `PKGBUILD` into the release. A trial release, whose tag
  has a `-`, gets none: Arch allows no `-` in a version.
- **FlatPark.** [Their recipe](https://github.com/flatpark/flatpark/tree/main/registry/io.github.koval01.pm-light) takes
  the program out of a release's `.deb`, by its SHA-256, and follows new releases by itself, pre-releases too. Read on
  2026-12-28: it adds a tray library they built, and the folder the tray icon is handed over in, and changes nothing else.
  The asset's name must keep ending in `-linux-x64.deb`.
- **Homebrew.** The official casks take only apps that Apple has notarized, which this one is not. Our own repository
  [koval01/homebrew-tap](https://github.com/koval01/homebrew-tap) serves the same:
  `brew install --cask koval01/tap/pm-light`. After a release, copy `recipes/homebrew/Casks/pm-light.rb` into its
  `Casks/`: its check audits the cask, installs it on a Mac and removes it. The cask tells how to allow the first start,
  and never takes the quarantine mark off by itself. Once releases are no longer pre-releases,
  `audit_exceptions/github_prerelease_allowlist.json` there goes.
- **Winget.** The manifests follow the latest schema, which is the one asked for (`WINGET_SCHEMA` in the script, checked
  against [its list](https://github.com/microsoft/winget-pkgs/blob/master/doc/manifest/README.md) before submitting). On
  Windows, run `winget validate --manifest <folder>`, allow local manifests once as an administrator with
  `winget settings --enable LocalManifestFiles`, and try `winget install --manifest <folder>`. Then propose the three
  files alone, one version in a pull request, to [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs). The
  first one asks to sign Microsoft's contributor agreement.

## Microsoft Store

`scripts/pack-msix.py` packs `pm-light.exe` with `packaging/windows/AppxManifest.xml`, on Windows with the Windows
SDK. The manifest holds the identity the Store gave the app (Partner Center, Product identity). The Store signs the
package, so no certificate is bought. A release carries it as `pm-light-<tag>-microsoft-store.msix`, which is what is
uploaded. A version there may not begin with 0, so the first number is one higher: 0.4.0 is 1.4.0.0.

On every push `scripts/check-msix.ps1` installs a copy of the package signed for that run alone, draws a mail in it,
switches its startup task, and starts a copy from outside, which has to hand over to the one running.

The Store has the app as PM Light Mail: PM Light was taken there. The package carries that name, the app itself does
not.

What is different in the package (`app/src/startup/package.rs`): it starts with the system through a task of its
manifest, and its notifications come under the package's own name. New files of the app lie in the package's own
folder, and go when it is removed. The session is kept in Windows' Credential Manager, as outside the package: signing
out takes it away, removing the app does not.

The submission is a person's step. It needs the address of a privacy policy (https://pm.koval-dev.org/privacy/), a
reason for `runFullTrust` (an ordinary desktop program, which no narrower right allows), and an account for the testers
in the notes for certification.

Read each place's rules again before submitting: they say what must be told about how a program and its recipe were
made.
