"""Shared Gemini transport for explicit, opt-in evaluations."""
import json
import os
from pathlib import Path
import time
import urllib.error
import urllib.request


def connect(model):
    key = os.environ.pop("GEMINI_API_KEY", None)
    if not key:
        path = os.environ.pop("GEMINI_ENV_FILE", None)
        if path:
            for line in Path(path).read_text().splitlines():
                if line.startswith("GEMINI_API_KEY="):
                    key = line.split("=", 1)[1].strip().strip('"').strip("'")
                    break
        if not key:
            raise ValueError("Set GEMINI_API_KEY or GEMINI_ENV_FILE")
    url = (
        "https://generativelanguage.googleapis.com/v1beta/models/"
        + model
        + ":generateContent"
    )

    def ask(body):
        req = urllib.request.Request(
            url,
            data=json.dumps(body).encode(),
            headers={"x-goog-api-key": key, "Content-Type": "application/json"},
        )
        for attempt in range(3):
            try:
                with urllib.request.urlopen(req, timeout=140) as response:
                    return json.load(response)
            except urllib.error.HTTPError as ex:
                if ex.code in (429, 500, 502, 503) and attempt < 2:
                    time.sleep(6 * (attempt + 1))
                    continue
                error = ex.read().decode(errors="replace").replace(key, "[redacted]")
                raise RuntimeError(f"API error {ex.code} {error[:540]}") from None

    return ask
