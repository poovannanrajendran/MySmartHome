"""Explicit local model demo using only built-in synthetic session facts."""

import argparse
from http.client import HTTPConnection, HTTPException
import json
import sys

FACTS = {
    "missing_power": "Some simulated power readings are missing.",
    "gap": "A simulated observation gap exceeded the coverage threshold.",
    "measured": "Measured energy coverage is unknown.",
    "interrupted": "The simulated session was interrupted; its exact end is unknown.",
}
MAX_RESPONSE = 4096


def request_model():
    payload = json.dumps({
        "model": "qwen3.5:4b",
        "prompt": "Choose one key for the most useful lead from these synthetic session facts. Reply with exactly the key, nothing else. " + json.dumps(FACTS),
        "stream": False,
        "think": False,
        "options": {"temperature": 0, "num_predict": 32},
    }).encode("utf-8")
    connection = HTTPConnection("127.0.0.1", 11434, timeout=30)
    try:
        connection.request(
            "POST", "/api/generate", body=payload,
            headers={"Content-Type": "application/json"},
        )
        with connection.getresponse() as response:
            return response.read(MAX_RESPONSE + 1) if response.status == 200 else b""
    finally:
        connection.close()


def choose_lead():
    try:
        body = request_model()
        if len(body) > MAX_RESPONSE:
            return None
        result = json.loads(body)
        selection = result.get("response") if isinstance(result, dict) else None
        return selection if isinstance(selection, str) and selection in FACTS else None
    except (OSError, ValueError, HTTPException):
        return None


def run(argv, output=sys.stdout, chooser=choose_lead):
    argparse.ArgumentParser(description=__doc__).parse_args(argv)
    try:
        selected = chooser()
    except (OSError, HTTPException):
        selected = None
    if not isinstance(selected, str) or selected not in FACTS:
        selected = next(iter(FACTS))
        print("Deterministic fallback (model unavailable or response invalid).", file=output)
    else:
        print(f"AI-selected lead: {selected}", file=output)
    print("Synthetic example; fixed evidence:", file=output)
    for key in [selected, *(key for key in FACTS if key != selected)]:
        print(f"- {FACTS[key]}", file=output)
    return 0


if __name__ == "__main__":
    sys.exit(run(sys.argv[1:]))
