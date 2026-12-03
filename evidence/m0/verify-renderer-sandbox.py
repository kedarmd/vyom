#!/usr/bin/env python3
"""Audit renderer callback / host process evidence without ambiguous PID matches.

This intentionally exits 2 when Chromium's PID namespace prevents an exact mapping.
Run while the app and its child processes are alive.
"""
import os
import re
import sys

root = int(sys.argv[1])
log = open(sys.argv[2], encoding="utf-8", errors="replace").read()
callbacks = [(int(pid), namespace, args) for pid, namespace, args in re.findall(
    r'RUNE_CEF_RENDERER_PROCESS_STARTED pid_in_namespace=(\d+) '
    r'pid_namespace=(\S+) process_args="([^"]*)"', log)]

children = {}
for entry in os.listdir("/proc"):
    if not entry.isdigit():
        continue
    try:
        fields = open(f"/proc/{entry}/stat").read().split(") ", 1)[1].split()
        children.setdefault(int(fields[1]), []).append(int(entry))
    except (OSError, ValueError, IndexError):
        pass

stack, pids = [root], []
while stack:
    pid = stack.pop()
    pids.append(pid)
    stack.extend(children.get(pid, ()))

processes, app_exes, all_args = [], set(), []
for pid in pids:
    try:
        argv = [x.decode(errors="replace") for x in open(f"/proc/{pid}/cmdline", "rb").read().split(b"\0") if x]
        args = " ".join(argv)
        all_args.append(args)
        exe = os.readlink(f"/proc/{pid}/exe")
        if os.path.basename(exe) == "rune_cef" and not any(x.startswith("--type=") for x in argv):
            app_exes.add(exe)
        status = open(f"/proc/{pid}/status").read().splitlines()
        fields = {x.split(":", 1)[0]: x.split(":", 1)[1].strip() for x in status if ":" in x}
        nspid = fields.get("NSpid", "").split()
        processes.append((pid, exe, nspid, fields.get("NoNewPrivs"), fields.get("Seccomp"), args))
    except OSError:
        continue

remote_debug = any("--remote-debugging-port" in a or "--remote-debugging-pipe" in a for a in all_args)
print(f"renderer_callbacks={len(callbacks)} callback_records={callbacks}")
print(f"app_executables={sorted(app_exes)} remote_debugging_switch_present={remote_debug}")
if remote_debug:
    print("FAIL remote debugging switch found", file=sys.stderr)
    sys.exit(1)
if len(app_exes) != 1:
    print("BLOCKED could not identify exactly one live Rune CEF browser process")
    sys.exit(2)

app_exe = next(iter(app_exes))
candidate_pids = set()
for callback_pid, namespace, callback_args in callbacks:
    candidates = [p for p in processes if p[1] == app_exe and p[2] and p[2][-1] == str(callback_pid)]
    candidate_pids.update(p[0] for p in candidates)
    print(f"callback pid_in_namespace={callback_pid} pid_namespace={namespace} "
          f"callback_process_args={callback_args[:180]} host_candidates={len(candidates)}")

for pid, exe, nspid, nnp, seccomp, args in processes:
    if pid in candidate_pids:
        print(f"candidate_host_pid={pid} NSpid={' '.join(nspid)} NoNewPrivs={nnp} "
              f"Seccomp={seccomp} argv={args[:180]}")

if candidate_pids:
    print("ambiguous_host_pid_candidates_are_not_attributed_to_renderer_callbacks=true")
print("BLOCKED exact renderer-to-host correlation: renderer callbacks report namespace PID 1; "
      "the sandbox denies /proc/self/ns/pid (pid_namespace=unavailable), and matching PID 1 "
      "to multiple zygote descendants would be ambiguous")
sys.exit(2)
