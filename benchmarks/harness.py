#!/usr/bin/env python3
"""Measure a process tree's RSS/CPU on Linux and print JSON.

Usage: harness.py <pid> [label]
This is a measurement helper, not a claim: compare only runs on the same
machine, OS, profile state, and scenario (see README.md).
"""
import json
import os
import sys
import time


def children(pid: int) -> list[int]:
    out = []
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        try:
            with open(f"/proc/{name}/stat", "rb") as f:
                parts = f.read().rsplit(b")", 1)[1].split()
            ppid = int(parts[1])
        except (OSError, IndexError, ValueError):
            continue
        if ppid == pid:
            out.append(int(name))
    return out


def tree(pid: int) -> list[int]:
    seen, stack = [], [pid]
    while stack:
        cur = stack.pop()
        if cur in seen:
            continue
        seen.append(cur)
        stack.extend(children(cur))
    return seen


def rss_kb(pid: int) -> int:
    try:
        with open(f"/proc/{pid}/status") as f:
            for line in f:
                if line.startswith("VmRSS:"):
                    return int(line.split()[1])
    except OSError:
        pass
    return 0


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    pid = int(sys.argv[1])
    label = sys.argv[2] if len(sys.argv) > 2 else str(pid)
    pids = tree(pid)
    print(json.dumps({
        "label": label,
        "timestamp": time.time(),
        "processes": len(pids),
        "rss_mb": round(sum(rss_kb(p) for p in pids) / 1024, 1),
        "pids": pids,
    }, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
