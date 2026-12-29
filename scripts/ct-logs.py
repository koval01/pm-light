#!/usr/bin/env python3
"""Renews the Certificate Transparency logs that Key Transparency trusts (core/src/transparency/logs.json).

    scripts/ct-logs.py

They come from the list Google publishes for Chrome. Its signature is checked with openssl by the key below, which was
published beside the list. Run it before every release: the app stops trusting a list older than 70 days.
"""

import base64
import hashlib
import json
import pathlib
import subprocess
import tempfile
import urllib.request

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
# The list is about 70 KB.
MOST = 4 * 1024 * 1024
# What comes before the point in the key of a log on P-256, as nearly all of them are.
P256 = bytes.fromhex("3059301306072a8648ce3d020106082a8648ce3d030107034200")


def fetch() -> tuple[bytes, bytes]:
    """The list and its signature."""
    with urllib.request.urlopen("https://www.gstatic.com/ct/log_list/v3/log_list.json", timeout=30) as answer:
        listed = answer.read(MOST)
    with urllib.request.urlopen("https://www.gstatic.com/ct/log_list/v3/log_list.sig", timeout=30) as answer:
        return listed, answer.read(MOST)


def check(listed: bytes, signature: bytes) -> None:
    with tempfile.TemporaryDirectory() as folder:
        at = pathlib.Path(folder)
        for name, content in (("key", KEY.encode()), ("list", listed), ("signature", signature)):
            (at / name).write_bytes(content)
        subprocess.run(
            ["openssl", "dgst", "-sha256", "-verify", at / "key", "-signature", at / "signature", at / "list"],
            check=True,
        )


def main() -> None:
    listed, signature = fetch()
    check(listed, signature)
    parsed = json.loads(listed)
    logs = []
    for operator in parsed["operators"]:
        for log in operator["logs"] + operator["tiled_logs"]:
            if not log["state"].keys() & {"usable", "qualified", "readonly"}:
                continue
            key = base64.b64decode(log["key"], validate=True)
            if hashlib.sha256(key).digest() != base64.b64decode(log["log_id"], validate=True):
                raise SystemExit(f"{log['description']}: its number is not the hash of its key")
            if not key.startswith(P256) or len(key) != len(P256) + 65:
                print(f"left out, not on P-256: {log['description']}")
                continue
            point = base64.b64encode(key.removeprefix(P256)).decode()
            logs.append({"name": log["description"], "id": log["log_id"], "point": point})
    kept = {"version": parsed["version"], "published": parsed["log_list_timestamp"], "logs": logs}
    OUT.write_text(json.dumps(kept, indent=1) + "\n")
    print(f"{len(logs)} logs of version {parsed['version']}, published {parsed['log_list_timestamp']}")


if __name__ == "__main__":
    main()
