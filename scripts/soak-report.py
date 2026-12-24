"""Judges what the long run wrote (app/src/soak.rs): memory that keeps growing, the program's own and with its
webviews, a peak of it between two minutes, a window that keeps a person waiting, a processor kept busy for no one,
processes that are never let go, a flood of requests, the same request asked again within a second with no
change between, errors Proton answered, and connections of the app's pages stopped at the door to nowhere. Prints the
figures and stops the run on what is clearly wrong; what is only worth a look becomes a warning on the run's page.
Numbers and paths without ids only.

    python3 -I scripts/soak-report.py <file>.soak [--accounts <n>] [--pressure] [--json <file>]
    python3 -I scripts/soak-report.py --self-test

`--accounts`: how many accounts were signed in. With several, one that was lost, mail of one listed in another, or an
account at rest asked for more or less than its unread mail once a minute, fails the run (app/src/soak/accounts.rs).
`--pressure`: the run was to measure again after the system's memory pressure, and a report without it fails.
`--json`: the figures, the warnings and the problems, for the report of the whole run (long-run-report.py).
"""

import json
import re
import sys

# Growth of the memory from the run's settled start to its end, in MB: a warning past the first, a failure past the
# second, which no cache explains.
GROWTH_WARNING = 50
GROWTH_FAILURE = 150
# A peak over the run's usual memory, in MB: a newsletter full of photographs takes some for a moment.
PEAK_WARNING = 150
PEAK_FAILURE = 400
# How long the window kept a person waiting, in ms. One wait in a hundred may be longer than the first; the longest of
# all past the second is a warning, and past the third the window was dead. CI's machines share their cores with
# others, so these are far wider than what the app is held to on a real one.
WAIT_WARNING = 200
LONGEST_WARNING = 2000
LONGEST_FAILURE = 10000
# The window found minimised after it was brought back: a moment is the window manager's, more is a window that is gone,
# and a run that drove nothing.
NOT_BACK_FAILURE = 10
# The processor's time in a minute in which no one asks anything of the app, in ms of one core: sync asks twice.
IDLE_WARNING = 1500
IDLE_FAILURE = 15000
# More processes at the end than settled, on average: a webview that is never let go keeps its own.
PROCESSES_WARNING = 2
# Requests in the busiest minute: sync asks every 30 seconds, and a person's clicks a few more.
MINUTE_WARNING = 100
MINUTE_FAILURE = 300
# The pictures of mail are counted apart: the app asks Proton's proxy once for each, and the run opens newsletters with
# dozens, one after another. The busiest minute measured had 657 of them.
PICTURES_FAILURE = 1000
# The same request again within a second, for each thousand actions of the run: the more is done, the more folders
# are left and come back to within a second. Before the rushes the limit was 100 in a run of about 2,400 actions, and a
# run with rushes, twice the actions, measured 35 in a thousand.
REPEATS_FAILURE_PER_THOUSAND = 40
# Proton refused to give one mail, a message or a conversation: the app asked for one that is not there, as it did
# when it took a conversation's id for a message's. A mail Proton deleted between the list and the click is the rare
# honest case.
MAIL_REFUSED_FAILURE = 5
# An account at rest is asked once a minute how much unread mail it has, and once more for what is new. Two of its checks
# may fall into one minute as the run counts them.
AT_REST_FAILURE = 4
# Minutes an account must have been at rest from end to end before the checks missing from them mean anything.
AT_REST_MINUTES = 5
ONE_MAIL = re.compile(r"4\d\d GET /mail/v4/(messages|conversations)/\{id\}")


def read(path):
    values, lines = {}, []
    with open(path, encoding="utf-8") as report:
        for line in report:
            line = line.rstrip("\n")
            lines.append(line)
            key, _, value = line.rpartition("=")
            values.setdefault(key, []).append(value)
    return values, lines


def mean(numbers):
    return sum(numbers) / len(numbers) if numbers else 0.0


def figures(values, key):
    return [int(n) for n in values.get(key, [""])[0].split(",") if n]


def settled_and_last(numbers):
    """The first quarter fills caches and pages; the last quarter is where a leak shows."""
    quarter = max(len(numbers) // 4, 2)
    return mean(numbers[quarter : 2 * quarter]), mean(numbers[-quarter:])


def judge_memory(values, key, what, problems, warnings):
    memory = figures(values, key)
    if not memory:
        return
    if len(memory) < 8:
        warnings.append(f"too few minutes to judge {what}")
        return
    settled, last = settled_and_last(memory)
    growth = last - settled
    print(f"{what}: {settled:.0f} MB settled, {last:.0f} MB at the end, {growth:+.0f} MB")
    after = figures(values, key.replace(" MB", " after pressure MB"))
    if after:
        # Once the run was over the system asked every process for memory back, as when memory runs short: what is
        # given back was a cache, and what stays is held.
        growth = after[0] - settled
        print(f"{what} after the system's memory pressure: {after[0]} MB, {growth:+.0f} MB held")
        what = f"{what} held after memory pressure"
    if growth > GROWTH_FAILURE:
        problems.append(f"{what} grew by {growth:.0f} MB")
    elif growth > GROWTH_WARNING:
        warnings.append(f"{what} grew by {growth:.0f} MB")


def judge_peaks(values, problems, warnings):
    peaks = figures(values, "peak memory MB")
    usual = sorted(figures(values, "memory MB"))
    if not peaks or not usual:
        return
    usual = usual[len(usual) // 2]
    highest = max(peaks)
    during = next((key.removeprefix("highest memory ") for key in values if key.startswith("highest memory ")), "")
    print(f"highest memory: {highest} MB, during {during}, against {usual} MB in a usual minute")
    over = f"the memory rose to {highest} MB during {during}, {highest - usual} MB over the usual"
    if highest - usual > PEAK_FAILURE:
        problems.append(over)
    elif highest - usual > PEAK_WARNING:
        warnings.append(over)


def judge_waits(values, problems, warnings):
    asked = int(values.get("waits asked", ["0"])[0])
    if not asked:
        problems.append("how long the window keeps a person waiting was not measured")
        return
    most, longest = int(values["waits most ms"][0]), int(values["waits longest ms"][0])
    waits = {k.removeprefix("longest wait "): int(v[0]) for k, v in values.items() if k.startswith("longest wait ")}
    slowest = max(waits, key=waits.get, default="")
    print(f"the window answered within {most} ms in 99 of 100 cases, and after {longest} ms at worst, during {slowest}")
    if longest > LONGEST_FAILURE:
        problems.append(f"the window was dead for {longest} ms during {slowest}")
    elif longest > LONGEST_WARNING:
        warnings.append(f"the window kept a person waiting for {longest} ms during {slowest}")
    if most > WAIT_WARNING:
        warnings.append(f"one wait in a hundred was longer than {most} ms")


def judge_window(values, problems):
    not_back = int(values.get("found minimised", ["0"])[0])
    if not_back > NOT_BACK_FAILURE:
        problems.append(f"the window was found minimised {not_back} times after it had been brought back")


def judge_processor(values, problems, warnings):
    spent = figures(values, "processor ms")
    if not any(spent):
        problems.append("the processor's time was not measured")
        return
    total = sum(spent) / 1000
    print(f"processor: {total:.0f} s in {len(spent)} minutes, {total / len(spent) / 0.6:.0f}% of one core on average, "
          f"{max(spent) / 600:.0f}% in the busiest minute")
    for how in ("quiet", "minimised"):
        if f"{how} processor ms" not in values:
            problems.append(f"the app was not measured left alone, {how}")
            continue
        idle = int(values[f"{how} processor ms"][0])
        print(f"left alone for a minute, {how}: {idle} ms of the processor")
        if idle > IDLE_FAILURE:
            problems.append(f"the app kept the processor busy for {idle} ms of a minute left alone, {how}")
        elif idle > IDLE_WARNING:
            warnings.append(f"the app took {idle} ms of the processor in a minute left alone, {how}")


def judge_repeats(values, problems, warnings):
    repeats = sum(int(v) for k, vs in values.items() if k.startswith("repeated ") for v in vs)
    actions = sum(int(v) for k, vs in values.items() if k.startswith("action ") for v in vs)
    if not repeats:
        return
    said = f"{repeats} requests asked again within a second, in {actions} actions"
    if repeats * 1000 > REPEATS_FAILURE_PER_THOUSAND * actions:
        problems.append(said)
    else:
        warnings.append(said)


def judge_accounts(values, expected, problems):
    if expected < 2:
        return
    figure = lambda key: int(values.get(key, ["0"])[0])
    started, kept, switches = figure("accounts"), figure("accounts at the end"), figure("account switches")
    minutes, asked, most = figure("minutes at rest"), figure("asked at rest"), figure("most at rest in a minute")
    print(f"accounts: {started} at the start, {kept} at the end, {switches} times another took the window")
    print(f"an account at rest: {asked} requests in {minutes} whole minutes, {most} in the busiest")
    if started != expected:
        problems.append(f"the run was to have {expected} accounts and began with {started}")
    if kept < started:
        problems.append(f"{started - kept} accounts were lost during the run")
    if not switches:
        problems.append("no other account ever took the window")
    if figure("mails of another account"):
        problems.append(f"{figure('mails of another account')} times a mail of one account was listed in another")
    if most > AT_REST_FAILURE:
        problems.append(f"{most} requests in one minute for an account at rest")
    if minutes < AT_REST_MINUTES:
        problems.append(f"no account was at rest long enough to judge: {minutes} minutes")
    elif asked * 2 < minutes:
        problems.append(f"an account at rest was asked for its mail {asked} times in {minutes} minutes")


def self_test():
    good = {
        "memory MB": "60,62,61,60", "peak memory MB": "80,95,70,66", "highest memory OpenMail": "95",
        "waits asked": "900", "waits most ms": "40", "waits longest ms": "700", "longest wait Folder": "700",
        "processor ms": "9000,8000,9000,7000", "quiet processor ms": "200", "minimised processor ms": "100",
    }

    def judged(**changed):
        values = {key: [value] for key, value in (good | {k.replace("_", " "): v for k, v in changed.items()}).items()}
        values = {key: value for key, value in values.items() if value != [None]}
        problems, warnings = [], []
        for judge in (judge_peaks, judge_waits, judge_processor):
            judge(values, problems, warnings)
        judge_window(values, problems)
        judge_repeats(values, problems, warnings)
        return len(problems), len(warnings)

    assert judged() == (0, 0)
    assert judged(peak_memory_MB="80,300,70,66") == (0, 1)
    assert judged(peak_memory_MB="80,900,70,66") == (1, 0)
    assert judged(waits_most_ms="350") == (0, 1)
    assert judged(waits_longest_ms="3000") == (0, 1)
    assert judged(waits_longest_ms="12000") == (1, 0)
    assert judged(waits_asked="0") == (1, 0)
    assert judged(found_minimised="3") == (0, 0)
    assert judged(found_minimised="300") == (1, 0)
    assert judged(processor_ms="") == (1, 0)
    assert judged(quiet_processor_ms="2000") == (0, 1)
    assert judged(minimised_processor_ms="40000") == (1, 0)
    assert judged(minimised_processor_ms=None) == (1, 0)
    assert judged(action_Step="4500", repeated_GET_x="156") == (0, 1)
    assert judged(action_Step="4500", repeated_GET_x="181") == (1, 0)
    assert judged(action_Step="2000", repeated_GET_x="100", repeated_PUT_y="20") == (1, 0)
    assert judged(repeated_GET_x="1") == (1, 0)
    assert judged(action_Step="4500") == (0, 0)

    two = {"accounts": "2", "accounts at the end": "2", "account switches": "20", "mails of another account": "0",
           "minutes at rest": "30", "asked at rest": "31", "most at rest in a minute": "2"}

    def accounts(expected=2, **changed):
        problems = []
        found = two | {key.replace("_", " "): value for key, value in changed.items()}
        judge_accounts({key: [value] for key, value in found.items()}, expected, problems)
        return len(problems)

    assert accounts() == 0
    assert accounts(accounts="1", accounts_at_the_end="1") == 1
    assert accounts(accounts_at_the_end="1") == 1
    assert accounts(account_switches="0") == 1
    assert accounts(mails_of_another_account="1") == 1
    assert accounts(most_at_rest_in_a_minute="5") == 1
    assert accounts(asked_at_rest="14") == 1
    assert accounts(minutes_at_rest="4", asked_at_rest="4") == 1
    assert accounts(expected=1, account_switches="0") == 0
    nothing = []
    judge_accounts({}, 2, nothing)
    assert nothing
    print("self-test passed")
    return 0


def main():
    if "--self-test" in sys.argv:
        return self_test()
    values, lines = read(sys.argv[1])
    expected = int(sys.argv[sys.argv.index("--accounts") + 1]) if "--accounts" in sys.argv[:-1] else 1
    written = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv[:-1] else None
    print("\n".join(lines))
    problems, warnings = [], []
    if not figures(values, "memory MB"):
        warnings.append("too few minutes to judge the memory")
    judge_memory(values, "memory MB", "memory", problems, warnings)
    # The program's own part of it: a leak in the program shows here, a webview's caches only in the whole.
    judge_memory(values, "own memory MB", "the program's own memory", problems, warnings)
    if figures(values, "memory MB") and not figures(values, "memory after pressure MB") and "--pressure" in sys.argv:
        problems.append("the memory was not measured after the system's memory pressure")
    judge_peaks(values, problems, warnings)
    judge_waits(values, problems, warnings)
    judge_window(values, problems)
    judge_accounts(values, expected, problems)
    judge_processor(values, problems, warnings)
    processes = figures(values, "processes")
    if len(processes) >= 8:
        settled, last = settled_and_last(processes)
        print(f"processes: {settled:.1f} settled, {last:.1f} at the end, {max(processes)} at most")
        if last - settled > PROCESSES_WARNING:
            warnings.append(f"the processes counted grew from {settled:.1f} to {last:.1f}")
    busiest = int(values.get("most in a minute", ["0"])[0])
    if busiest > MINUTE_FAILURE:
        problems.append(f"{busiest} requests in one minute")
    elif busiest > MINUTE_WARNING:
        warnings.append(f"{busiest} requests in one minute")
    pictures = int(values.get("most pictures in a minute", ["0"])[0])
    if pictures > PICTURES_FAILURE:
        problems.append(f"{pictures} pictures of mail asked for in one minute")
    judge_repeats(values, problems, warnings)
    answered = {
        key.removeprefix("answered "): int(value)
        for key, found in values.items()
        if key.startswith("answered ")
        for value in found
    }
    mail_refused = sum(count for kind, count in answered.items() if ONE_MAIL.fullmatch(kind))
    if mail_refused > MAIL_REFUSED_FAILURE:
        problems.append(f"Proton refused {mail_refused} requests for one mail")
    elif mail_refused:
        warnings.append(f"Proton refused {mail_refused} requests for one mail")
    others = sum(answered.values()) - mail_refused
    if others:
        warnings.append(f"Proton answered {others} other requests with an error")
    # A page of the app reached for the network on its own, and the door to nowhere stopped it (app/src/nowhere.rs).
    turned_away = int(values.get("turned away at the door to nowhere", ["0"])[0])
    if turned_away:
        warnings.append(f"{turned_away} connections of the app's pages were turned away at the door to nowhere")
    for warning in warnings:
        print(f"::warning::{warning}")
    for problem in problems:
        print(f"::error::{problem}")
    if written:
        with open(written, "w", encoding="utf-8") as report:
            json.dump({"values": {key: found[0] for key, found in values.items() if key}, "warnings": warnings,
                       "problems": problems}, report)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
