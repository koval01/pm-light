#!/usr/bin/env bash
# Hands a session of the test account to GitHub, for the account check and the long run in .github/workflows. Run by
# the maintainer on their own Mac; macOS asks before it lets the session out of the keychain. The session goes straight
# from the keychain into GitHub's secret store and is never shown or written anywhere.
#
# The session is CI's own from then on: each run renews its tokens and hands them back (core/examples/renew_session.rs),
# and the copy it came from is signed out at its next renewal. So it comes from a test build with an identifier of its
# own, signed in to the test account and never opened again, never from the app itself:
#
#   scripts/live-session.sh org.koval-dev.pm-light-signin-test
#
# The long run signs in a second test account beside the first. Its session is handed over the same way, from a test
# build with yet another identifier:
#
#   scripts/live-session.sh org.koval-dev.pm-light-second-test second
#
# The renewed tokens reach GitHub through SESSION_WRITER, a fine-grained token for this repository alone that may
# write its secrets, kept in the same environment. Without it no run begins.
#
# The first run also makes the environment `live-account`, whose secret only a run from main can read. It asks for no
# approval: only the maintainer can start the check, and main takes nothing but reviewed pull requests. Run it again
# whenever the check says the session needs to be handed over anew.
set -euo pipefail

repo=koval01/pm-light
service=${1:?the identifier of the test build the session comes from}
case "${2:-}" in
    "") secret=LIVE_SESSION ;;
    second) secret=LIVE_SESSION_SECOND ;;
    *) echo "the second argument is \"second\" or nothing" >&2; exit 1 ;;
esac
if [ "$service" = org.koval-dev.pm-light ]; then
    echo "that is the app's own session: CI would sign the app out at its first renewal" >&2
    exit 1
fi

gh api -X PUT "repos/$repo/environments/live-account" --input - >/dev/null <<JSON
{
  "wait_timer": 0,
  "reviewers": [],
  "deployment_branch_policy": { "protected_branches": true, "custom_branch_policies": false }
}
JSON
echo "the environment live-account takes runs from main only"

session=$(security find-generic-password -s "$service" -a session -w)
if grep -q '"sealed"' <<< "$session"; then
    echo "this session is sealed with the app password: the check could not open it" >&2
    exit 1
fi
printf '%s' "$session" | gh secret set "$secret" --env live-account --repo "$repo"
unset session
echo "the session is in GitHub as $secret. Do not open that test build again: it and CI would sign each other out"
if ! grep -q '^SESSION_WRITER' <<< "$(gh secret list --env live-account --repo "$repo")"; then
    echo "SESSION_WRITER is missing, so no run would begin. Make a fine-grained token for $repo alone, with write"
    echo "access to its secrets and environments, then:"
    echo "  gh secret set SESSION_WRITER --env live-account --repo $repo"
fi
