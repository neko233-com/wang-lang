#!/usr/bin/env python3
"""A small real loopback test of checked packed/owned TCP Result in three lanes."""
import concurrent.futures
import pathlib
import shutil
import socket
import subprocess
import sys
import tempfile

if not __debug__:
    raise RuntimeError("run with Python assertions enabled")

repo = pathlib.Path(__file__).resolve().parent.parent
wang = pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else repo / "target/debug/wang"

def run(command, work, timeout=30):
    result = subprocess.run([str(part) for part in command], cwd=work, capture_output=True,
                            timeout=timeout, text=True)
    if result.returncode:
        raise RuntimeError(f"{command}: {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout

def one_exchange(listener):
    conn, _ = listener.accept()
    with conn:
        conn.settimeout(3)
        request = bytearray()
        while len(request) < 4:
            data = conn.recv(4 - len(request))
            if not data:
                raise AssertionError("premature exchange EOF")
            request.extend(data)
        assert request == b"ping", request
        conn.sendall(b"pong")

with tempfile.TemporaryDirectory(prefix="wang-net-result-") as raw:
    work = pathlib.Path(raw)
    shutil.copyfile(repo / "tests/NetTypedResult.test.wang", work / "Main.wang")
    check = run([wang, "check", "Main.wang", "--json"], work)
    import json
    assert json.loads(check)["ok"]
    run([wang, "build", "Main.wang", "--target", "native", "-o", "native"], work)
    run([wang, "build-bin", "Main.wang", "--backend", "vm", "-o", "wbc"], work)
    suffix = ".exe" if sys.platform == "win32" else ""
    commands = ([wang, "run", "Main.wang", "--"], [work / ("native/Main" + suffix)],
                [work / ("wbc/Main" + suffix)])
    for label, command in zip(("source VM", "native", "WBC"), commands):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen(2)
            listener.settimeout(5)
            address = f"127.0.0.1:{listener.getsockname()[1]}"
            with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
                server = pool.submit(one_exchange, listener)
                output = run([*command, address], work, timeout=8)
                server.result(timeout=5)
            listener.setblocking(False)
            try:
                duplicate, _ = listener.accept()
            except BlockingIOError:
                pass
            else:
                duplicate.close()
                raise AssertionError("unexpected replayed connection")
            assert output.strip() == "typed TCP Result passed", output
            print(label + ": typed TCP Result passed")
