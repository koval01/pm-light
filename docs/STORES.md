# Package managers

Where PM Light can be installed from besides the [releases](https://github.com/koval01/pm-light/releases), and what
each place needs. All of them hand out the files of a release, built by CI, and check them by SHA-256.

| Place                  | What it takes                                   | State             |
| ---------------------- | ----------------------------------------------- | ----------------- |
| AUR, `pm-light-bin`    | a PKGBUILD around the `.deb`                    | not submitted yet |
| Homebrew, an own tap   | a cask around the macOS archive                 | not submitted yet |
| Winget                 | three manifests around the Windows archive      | not submitted yet |

## Making the recipes

After a release, with its `SHA256SUMS` downloaded:

```bash
scripts/store-recipes.py v0.3.0 SHA256SUMS recipes
```

That writes the PKGBUILD, the cask and the manifests, with the version and the sums filled in. It sends nothing.
`scripts/check.sh` runs its self-test.

## Submitting

Each needs an account, and is a person's step:

- **AUR.** Copy `recipes/aur/pm-light-bin/PKGBUILD` into a clone of `ssh://aur@aur.archlinux.org/pm-light-bin.git`, run
  `makepkg --printsrcinfo > .SRCINFO`, commit both and push.
- **Homebrew.** The official casks take only apps that Apple has notarized, which this one is not. A repository named
  `homebrew-tap` with the cask in `Casks/` serves the same: `brew install --cask koval01/tap/pm-light`. The cask tells
  how to allow the first start, and never takes the quarantine mark off by itself.
- **Winget.** Run `winget validate` on the folder, then propose it to
  [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs). The first pull request asks to sign Microsoft's
  contributor agreement.

Read each place's rules again before submitting: they say what must be told about how a program and its recipe were
made.
