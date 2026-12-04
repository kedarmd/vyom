#!/usr/bin/env python3
"""Sample PSS, aggregate CPU, and host memory pressure for a live Vyom CEF root PID."""
import os, sys, time
root = int(sys.argv[1])
duration = int(sys.argv[2]) if len(sys.argv) > 2 else 10
ticks = os.sysconf('SC_CLK_TCK')
print('elapsed_s,process_count,tree_pss_kb,tree_cpu_percent,mem_available_kb,swap_free_kb')
start = time.monotonic(); previous_time = start; previous_cpu = None
while time.monotonic() - start <= duration:
    children = {}
    for entry in os.listdir('/proc'):
        if not entry.isdigit(): continue
        try:
            rest = open(f'/proc/{entry}/stat').read().split(') ', 1)[1].split()
            children.setdefault(int(rest[1]), []).append(int(entry))
        except (OSError, ValueError, IndexError): pass
    stack, pids = [root], []
    while stack:
        pid = stack.pop(); pids.append(pid); stack.extend(children.get(pid, ()))
    total, cpu_ticks = 0, 0
    for pid in pids:
        try:
            fields = open(f'/proc/{pid}/stat').read().split(') ',1)[1].split()
            cpu_ticks += int(fields[11]) + int(fields[12])
        except (OSError, ValueError, IndexError): pass
        try:
            for line in open(f'/proc/{pid}/smaps_rollup'):
                if line.startswith('Pss:'):
                    total += int(line.split()[1]); break
        except OSError: pass
    values = {}
    for line in open('/proc/meminfo'):
        key, value = line.split(':', 1)
        if key in ('MemAvailable', 'SwapFree'): values[key] = int(value.split()[0])
    now = time.monotonic(); elapsed = now - start
    cpu_percent = 0.0 if previous_cpu is None else max(0, cpu_ticks - previous_cpu) / ticks / max(now-previous_time, .001) * 100
    print(f'{elapsed:.2f},{len(pids)},{total},{cpu_percent:.1f},{values.get("MemAvailable",0)},{values.get("SwapFree",0)}', flush=True)
    previous_cpu, previous_time = cpu_ticks, now
    time.sleep(1)
