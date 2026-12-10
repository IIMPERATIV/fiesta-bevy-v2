#!/usr/bin/env python3
"""Run the Frida font probe against a Fiesta client binary.

Spawns the target, loads tools/research/font_probe.js, writes one JSON object
per line and stops after --seconds. The probe is read-only.

Usage:
    python tools/research/font_probe.py --exe CLIENT/Fiesta.bin --cwd CLIENT --out font.jsonl

Dependency: pip install frida
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

try:
    import frida
except ImportError:  # pragma: no cover - the runtime path is the point
    frida = None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", required=True, help="client executable (Fiesta.bin)")
    parser.add_argument("--cwd", help="working directory for the client root")
    parser.add_argument("--script", default="tools/research/font_probe.js")
    parser.add_argument("--out", default="font-probe.jsonl")
    parser.add_argument("--seconds", type=float, default=60.0)
    parser.add_argument(
        "--arg",
        action="append",
        default=[],
        help="extra argument passed to the client (repeatable)",
    )
    args = parser.parse_args()

    if frida is None:
        print(
            "font_probe: the Python 'frida' package is not installed. "
            "Install it with: pip install frida",
            file=sys.stderr,
        )
        return 2

    exe = Path(args.exe)
    if not exe.is_file():
        print(f"font_probe: executable not found: {exe}", file=sys.stderr)
        return 2
    script_path = Path(args.script)
    if not script_path.is_file():
        print(f"font_probe: script not found: {script_path}", file=sys.stderr)
        return 2
    source = script_path.read_text(encoding="utf-8")
    cwd = args.cwd or str(exe.parent)

    device = frida.get_local_device()
    argv = [str(exe)] + args.arg
    try:
        pid = device.spawn(argv, cwd=cwd)
    except Exception as error:  # frida raises its own error type
        print(f"font_probe: spawn failed: {error}", file=sys.stderr)
        return 2

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    session = None
    try:
        session = device.attach(pid)
        script = session.create_script(source)

        with out_path.open("w", encoding="utf-8") as out:

            def on_message(message, data):
                if message.get("type") == "send":
                    out.write(json.dumps(message["payload"], ensure_ascii=False) + "\n")
                    out.flush()
                elif message.get("type") == "error":
                    print(f"font_probe: script error: {message.get('description')}", file=sys.stderr)

            script.on("message", on_message)
            script.load()
            device.resume(pid)
            print(f"font_probe: pid={pid} cwd={cwd} out={out_path}")
            time.sleep(max(0.0, args.seconds))
    finally:
        try:
            device.kill(pid)
        except Exception:
            pass
        if session is not None:
            try:
                session.detach()
            except Exception:
                pass

    print(f"font_probe: wrote {out_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
