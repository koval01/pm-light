#!/usr/bin/env bash
# In the machine: a made-up mail through both engines, and a file, in a debug build. $1 is a word for the display.
set -u
talk=$HOME/talk-$1; rm -rf "$talk"; mkdir -p "$talk"; number=0
ask() {
    number=$((number + 1))
    echo -n "$number $1" > "$talk/ask.part"; mv "$talk/ask.part" "$talk/ask"
    for _ in $(seq 100); do [ "$(head -1 "$talk/state" 2>/dev/null)" = "number=$number" ] && return 0; sleep 0.2; done
    echo "no answer to $1"
}
case $2 in
    start)
        systemd-run --user --unit="eng-$1" -E PML_JOURNAL_ECHO=1 -E RUST_BACKTRACE=1 ${3:+-E "$3"} "$HOME/pm-light-debug" "--check-systems=$talk"
        sleep 12; number=0; ask state; ask mailbox; sleep 1; echo "$number" > "$talk/number" ;;
    ask) number=$(cat "$talk/number"); ask "$3"; echo "$number" > "$talk/number"; sleep 5 ;;
    end) journalctl --user -u "eng-$1" --no-pager -o cat; systemctl --user stop "eng-$1" ;;
esac
