## What changes

<!-- What this does and why. Link the issue it closes, if any: "Closes #123". -->

## How it was checked

<!-- Tests added, and how each was proven by breaking the code. For the window: the sizes and systems looked at. -->

## Checklist

- [ ] `scripts/check.sh` passes.
- [ ] `scripts/platforms.sh` passes, or the change cannot touch Windows or Linux.
- [ ] New code has tests, and each new test was seen failing on broken code.
- [ ] Code that guards something, or reads what a stranger sends: tested for what it refuses as well as what it lets in,
      with its limits, and `scripts/mutants.sh` finds nothing it can change there unnoticed.
- [ ] No check is switched off, no fallback is weaker, and no secret reaches a log, an error, an argument or a URL.
- [ ] A change to the window: looked at at 900 by 580 and at full screen, and the screen pictures written anew if
      it is meant to be seen.
- [ ] New interface text is in `app/ui/say.slint` and in every `app/lang` file.
- [ ] AI had no part in this, or each commit it had a part in names it in a `Co-Authored-By:` trailer and the
      description above says what it did. Every line of it was read, understood and checked by a person.
- [ ] Everything written is in English, outside `app/lang`.
- [ ] Nothing personal reaches the journal.
- [ ] `docs/PROTOCOL.md` records a new API call, and `docs/SECURITY.md` a change to security.
- [ ] No unofficial behaviour towards Proton: no impersonation, no CAPTCHA bypass, no automatic sign-in retries.
