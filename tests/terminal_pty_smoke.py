#!/usr/bin/env python3
"""Exercise interactive REPL behavior through a real pseudo-terminal (PTY)."""

import fcntl
import os
import pty
import select
import struct
import subprocess
import sys
import termios
import time


def run_in_pty(command, input_bytes):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
    process = subprocess.Popen(
        command,
        stdin=slave,
        stdout=slave,
        stderr=slave,
        close_fds=True,
    )
    os.close(slave)
    output = bytearray()
    try:
        os.write(master, input_bytes)
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            if process.poll() is not None:
                while select.select([master], [], [], 0)[0]:
                    try:
                        chunk = os.read(master, 65536)
                    except OSError:
                        break
                    if not chunk:
                        break
                    output.extend(chunk)
                break
            readable, _, _ = select.select([master], [], [], 0.1)
            if readable:
                try:
                    chunk = os.read(master, 65536)
                except OSError:
                    break
                if not chunk:
                    break
                output.extend(chunk)
        else:
            process.kill()
            raise AssertionError("CLI did not exit within 20 seconds")
    finally:
        os.close(master)
        if process.poll() is None:
            process.kill()
        process.wait(timeout=5)

    if process.returncode != 0:
        raise AssertionError(
            f"CLI exited with {process.returncode}: "
            f"{output.decode(errors='replace')[-2000:]}"
        )
    return bytes(output)


def assert_raster_rendered(output, expected_redraws):
    redraws = output.count(b"\\x1b[2J\\x1b[H")
    assert redraws == expected_redraws, (
        f"expected {expected_redraws} session redraws, got {redraws}"
    )
    assert b"\\x1b[38;2;" in output, "ANSI true-colour foreground missing"
    assert "▀".encode() in output, "half-block raster output missing"
    assert b"glyphs:" not in output, "TTY unexpectedly fell back to glyph trace"


def main():
    if len(sys.argv) != 3:
        raise SystemExit("usage: terminal_pty_smoke.py SHELLVETICA_BIN FONT_PATH")

    binary, font = sys.argv[1:]
    common = [binary, "--font", font, "--interactive"]

    # Host-side REPL must not reserve command-like strings. They are both
    # appended to the same source buffer and passed through font shaping.
    colon_q = run_in_pty(common, b"help\\n:q\\n\\x04")
    assert_raster_rendered(colon_q, expected_redraws=2)

    colon_quit = run_in_pty(common, b"help\\n:quit\\n\\x04")
    assert_raster_rendered(colon_quit, expected_redraws=2)

    # Ctrl-D on an empty input line is the terminal transport's EOF signal.
    eof = run_in_pty(common, b"help\\n\\x04")
    assert_raster_rendered(eof, expected_redraws=1)

    # Diagnostic mode follows the same font-owned command path.
    traced = run_in_pty(common + ["--trace"], b"help\\nversion\\n:q\\n\\x04")
    assert traced.count(b"glyphs:") == 3, "expected one trace per entered line"
    assert b"\\x1b[38;2;" not in traced, "--trace unexpectedly rendered ANSI graphics"
    assert b"invalid input:" not in traced, "single-line input was rejected"

    print(
        "PTY smoke test passed: font-owned input, Ctrl-D EOF, "
        "TTY raster rendering, and --trace"
    )


if __name__ == "__main__":
    main()
