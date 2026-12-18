"""Check a release build with DIOMETRA_EMBED_INSPECTOR=1 on a disposable tab."""
import json
import subprocess
import time
import bench_header as m


def inspector(*args):
    return json.loads(subprocess.check_output([m.exe, "inspector", m.session, *args]))


m.browser("--engine", "chrome", "open", "about:blank")
try:
    m.browser("eval", "document.body.innerHTML='<main><h1>Test heading</h1><button>OK</button></main>';true")
    assert inspector() == {"open": True, "existing": False}
    assert inspector() == {"open": True, "existing": True}
    for _ in range(20):
        if json.loads(m.browser("eval", """document.querySelector('diometra-inspector')
          .shadowRoot.getElementById('meta').textContent.includes('Live')""")):
            break
        time.sleep(0.1)
    else:
        raise AssertionError("inspector did not start")
    assert inspector("close") == {"open": False}
    assert json.loads(m.browser("eval", "document.querySelectorAll('diometra-inspector,[data-diometra-overlay]').length")) == 0
    print("Verified CLI mount, duplicate protection and complete removal.")
finally:
    m.browser("close")
