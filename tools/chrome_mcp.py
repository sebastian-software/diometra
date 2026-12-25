"""Start one local test page with its own Chrome profile and stdio MCP server."""
from contextlib import ExitStack, contextmanager
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import bench_header as m


class EndpointTimeout(RuntimeError):
    """Chrome started but did not publish its local endpoint in time."""


def start_browser(stack, url, width):
    # Only retry startup. Never repeat an inspection, assertion or user action.
    try:
        return stack.enter_context(browser(url, width))
    except EndpointTimeout:
        print("Chrome endpoint timed out. Retrying once in a fresh profile.", file=sys.stderr)
        return stack.enter_context(browser(url, width))


@contextmanager
def browser(url, width):
    with tempfile.TemporaryDirectory(prefix="diometra-mcp-") as directory:
        root = Path(directory)
        profile = root / "profile"
        port = profile / "DevToolsActivePort"
        args = [os.environ["CHROME"], "--headless=new", "--remote-debugging-port=0",
                f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check",
                "--disable-background-networking", "--use-mock-keychain", f"--window-size={width},900",
                url]
        with subprocess.Popen(args) as chrome:
            try:
                for _ in range(150):
                    if chrome.poll() is not None:
                        raise RuntimeError("Chrome exited during startup")
                    if port.exists() and len(lines := port.read_text().splitlines()) == 2:
                        break
                    time.sleep(.1)
                else:
                    raise EndpointTimeout("No Chrome debugging endpoint")
                endpoint = f"ws://127.0.0.1:{lines[0]}{lines[1]}"
                yield endpoint
            finally:
                chrome.terminate()


@contextmanager
def session(url, ready="h1", width=1440, *, review=None, isolate=False):
    with ExitStack() as stack:
        endpoint = start_browser(stack, url, width)
        env = dict(os.environ, DIOMETRA_CDP=endpoint)
        env.pop("DIOMETRA_TARGET", None)
        env.pop("DIOMETRA_KEYBOARD_CDP", None)
        if isolate:
            env["DIOMETRA_KEYBOARD_CDP"] = start_browser(stack, url, width)
        with subprocess.Popen([m.exe, "mcp", *([review] if review else [])], env=env, text=True,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE) as m.server:
            try:
                # Chrome can expose its port before parsing the local document.
                for _ in range(100):
                    try:
                        m.tool("inspect", selector=ready, fields=["geometry"])
                    except AssertionError as error:
                        if not any(reason in str(error) for reason in (
                            "missing, ambiguous or detached target",
                            "select exactly one page with DIOMETRA_TARGET",
                            # Navigation can replace the initial about:blank context
                            # between locating the body and reading its geometry.
                            "CDP failed at Runtime.callFunctionOn",
                        )):
                            raise
                        time.sleep(.05)
                        continue
                    break
                else:
                    raise RuntimeError("Fixture not ready")
                yield endpoint
            finally:
                m.server.stdin.close()
