#!/usr/bin/env python3
"""Renews the Certificate Transparency logs that Key Transparency trusts (core/src/transparency/logs.json).

    scripts/ct-logs.py          writes the list anew
    scripts/ct-logs.py --test   checks its own rules, without the network

They come from the list Google publishes for Chrome. Its signature is checked with openssl by the key below, which was
published beside the list. Run it before every release: the app stops trusting a list older than 70 days.
"""

import base64
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile

KEY = """-----BEGIN PUBLIC KEY-----
MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAsu0BHGnQ++W2CTdyZyxv
HHRALOZPlnu/VMVgo2m+JZ8MNbAOH2cgXb8mvOj8flsX/qPMuKIaauO+PwROMjiq
fUpcFm80Kl7i97ZQyBDYKm3MkEYYpGN+skAR2OebX9G2DfDqFY8+jUpOOWtBNr3L
rmVcwx+FcFdMjGDlrZ5JRmoJ/SeGKiORkbbu9eY1Wd0uVhz/xI5bQb0OgII7hEj+
i/IPbJqOHgB8xQ5zWAJJ0DmG+FM6o7gk403v6W3S8qRYiR84c50KppGwe4YqSMkF
bLDleGQWLoaDSpEWtESisb4JiLaY4H+Kk0EyAhPSb+49JfUozYl+lf7iFN3qRq/S
IXXTh6z0S7Qa8EYDhKGCrpI03/+qprwy+my6fpWHi6aUIk4holUCmWvFxZDfixox
K0RlqbFDl2JXMBquwlQpm8u5wrsic1ksIv9z8x9zh4PJqNpCah0ciemI3YGRQqSe
/mRRXBiSn9YQBUPcaeqCYan+snGADFwHuXCd9xIAdFBolw9R9HTedHGUfVXPJDiF
4VusfX6BRR/qaadB+bqEArF/TzuDUr6FvOR4o8lUUxgLuZ/7HO+bHnaPFKYHHSm+
+z1lVDhhYuSZ8ax3T0C3FZpb7HMjZtpEorSV5ElKJEJwrhrBCMOD8L01EoSPrGlS
1w22i9uGHMn/uGQKo28u7AsCAwEAAQ==
-----END PUBLIC KEY-----
"""
OUT = pathlib.Path(__file__).parent.parent / "core/src/transparency/logs.json"
SOURCE = "https://www.gstatic.com/ct/log_list/v3/log_list"
# The list is about 70 KB.
MOST = 4 * 1024 * 1024
# What comes before the point in the key of a log on P-256, as nearly all of them are.
P256 = bytes.fromhex("3059301306072a8648ce3d020106082a8648ce3d030107034200")


def fetch(address: str) -> bytes:
    # curl, held to HTTPS and following no redirects: urllib would open a file:// address as well.
    ask = ["curl", "--proto", "=https", "--fail", "--silent", "--show-error", "--max-time", "30"]
    return subprocess.run([*ask, "--max-filesize", str(MOST), address], check=True, capture_output=True).stdout


def openssl(*arguments: object) -> None:
    subprocess.run(["openssl", *map(str, arguments)], check=True, capture_output=True)


def check(listed: bytes, signature: bytes, key: str) -> None:
    with tempfile.TemporaryDirectory() as folder:
        at = pathlib.Path(folder)
        for name, content in (("key", key.encode()), ("list", listed), ("signature", signature)):
            (at / name).write_bytes(content)
        openssl("dgst", "-sha256", "-verify", at / "key", "-signature", at / "signature", at / "list")


def renewed(listed: bytes, signature: bytes, key: str) -> dict:
    """What the app keeps of the list, once its signature and the logs' numbers hold."""
    check(listed, signature, key)
    parsed = json.loads(listed)
    logs = []
    for operator in parsed["operators"]:
        for log in operator["logs"] + operator["tiled_logs"]:
            if not log["state"].keys() & {"usable", "qualified", "readonly"}:
                continue
            log_key = base64.b64decode(log["key"], validate=True)
            if hashlib.sha256(log_key).digest() != base64.b64decode(log["log_id"], validate=True):
                raise ValueError(f"{log['description']}: its number is not the hash of its key")
            if not log_key.startswith(P256) or len(log_key) != len(P256) + 65:
                print(f"left out, not on P-256: {log['description']}")
                continue
            point = base64.b64encode(log_key.removeprefix(P256)).decode()
            logs.append({"name": log["description"], "id": log["log_id"], "point": point})
    return {"version": parsed["version"], "published": parsed["log_list_timestamp"], "logs": logs}


def test() -> None:
    def log(name: str, key: bytes, state: str, number: bytes | None = None) -> dict:
        number = number or hashlib.sha256(key).digest()
        texts = [base64.b64encode(part).decode() for part in (key, number)]
        return {"description": name, "key": texts[0], "log_id": texts[1], "state": {state: {}}}

    def listing(*logs: dict) -> bytes:
        operators = [{"logs": logs[:1], "tiled_logs": logs[1:]}]
        return json.dumps({"version": "1", "log_list_timestamp": "now", "operators": operators}).encode()

    def refused(error: type[Exception], *arguments: object) -> None:
        try:
            renewed(*arguments)
        except error:
            return
        raise SystemExit("self-test: took what it has to refuse")

    with tempfile.TemporaryDirectory() as folder:
        at = pathlib.Path(folder)
        openssl("ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", at / "secret")
        openssl("ec", "-in", at / "secret", "-pubout", "-out", at / "public")
        public = (at / "public").read_text()

        def signed(content: bytes) -> bytes:
            (at / "list").write_bytes(content)
            openssl("dgst", "-sha256", "-sign", at / "secret", "-out", at / "signature", at / "list")
            return (at / "signature").read_bytes()

        good = P256 + bytes([4]) + bytes(64)
        content = listing(log("a", good, "usable"), log("b", good, "retired"), log("c", good + b"0", "usable"))
        signature = signed(content)
        kept = renewed(content, signature, public)
        if [one["name"] for one in kept["logs"]] != ["a"] or len(base64.b64decode(kept["logs"][0]["point"])) != 65:
            raise SystemExit("self-test: kept other logs than it should")
        refused(subprocess.CalledProcessError, content + b" ", signature, public)
        refused(subprocess.CalledProcessError, content, signature, KEY)
        wrong = listing(log("a", good, "usable", bytes(32)))
        refused(ValueError, wrong, signed(wrong), public)
    print("self-test passed")


def main() -> None:
    kept = renewed(fetch(SOURCE + ".json"), fetch(SOURCE + ".sig"), KEY)
    OUT.write_text(json.dumps(kept, indent=1) + "\n")
    print(f"{len(kept['logs'])} logs of version {kept['version']}, published {kept['published']}")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
