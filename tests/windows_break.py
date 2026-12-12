"""Run from a Windows console after cargo build --release."""
import signal
import socket
import subprocess
from pathlib import Path

with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    port = str(sock.getsockname()[1])

binary = Path("target/release/servetill.exe").resolve()
with subprocess.Popen(
    [binary, "--timeout", "5000", "node fixture.mjs child " + port, port, "node fixture.mjs sleep"],
    cwd="tests/fixture", creationflags=subprocess.CREATE_NEW_PROCESS_GROUP,
    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace",
) as child:
    for line in child.stdout:
        print(line, end="")
        if "running tests" in line:
            child.send_signal(signal.CTRL_BREAK_EVENT)
            break
    log, _ = child.communicate(timeout=5)
    print(log)
    assert child.returncode == 130, child.returncode
with socket.socket() as sock:
    sock.bind(("127.0.0.1", int(port)))
print("CTRL+Break passed, port released")
