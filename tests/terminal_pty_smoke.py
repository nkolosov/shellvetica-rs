#!/usr/bin/env python3
"""Exercise the CLI through a real pseudo-terminal (PTY)."""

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


def main():
    if len(sys.argv) != 3:
        raise SystemExit("usage: terminal_pty_smoke.py SHELLVETICA_BIN FONT_PATH")

    binary, font = sys.argv[1:]
    common = [binary, "--font", font, "--interactive"]

    rendered = run_in_pty(common, b"help\\n:q\\n")
    assert b"\\x1b[2J\\x1b[H" in rendered, "TTY session was not redrawn"
    assert b"\\x1b[38;2;" in rendered, "ANSI true-colour foreground missing"
    assert "▀".encode() in rendered, "half-block raster output missing"
    assert b"glyphs:" not in rendered, "TTY unexpectedly fell back to glyph trace"

    traced = run_in_pty(common + ["--trace"], b"help\\n:q\\n")
    assert b"glyphs:" in traced, "--trace did not force diagnostic output"
    assert b"\\x1b[38;2;" not in traced, "--trace unexpectedly rendered ANSI graphics"

    print("PTY smoke test passed: TTY raster rendering and --trace fallback")


if __name__ == "__main__":
    main()
