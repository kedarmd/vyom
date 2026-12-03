#!/usr/bin/env python3
"""Correlate CEF renderer callbacks with host-visible PID namespaces and seccomp state."""
import os, re, sys
root = int(sys.argv[1])
log_path = sys.argv[2]
log = open(log_path).read()
callback_pids = [int(x) for x in re.findall(r'RUNE_CEF_RENDERER_PROCESS_STARTED pid_in_namespace=(\d+)', log)]
children = {}
for entry in os.listdir('/proc'):
    if not entry.isdigit(): continue
    try:
        rest = open(f'/proc/{entry}/stat').read().split(') ', 1)[1].split()
        children.setdefault(int(rest[1]), []).append(int(entry))
    except (OSError, ValueError, IndexError): pass
stack, found, all_args = [root], [], []
while stack:
    pid = stack.pop(); stack.extend(children.get(pid, ()))
    try:
        args = open(f'/proc/{pid}/cmdline','rb').read().replace(b'\0',b' ').decode(errors='replace')
        all_args.append(args)
        status = open(f'/proc/{pid}/status').read().splitlines()
        fields = {line.split(':',1)[0]:line.split(':',1)[1].strip() for line in status if ':' in line}
        nspid = fields.get('NSpid','').split()
        if len(nspid) > 1 and nspid[-1] in {str(x) for x in callback_pids} and fields.get('NoNewPrivs') == '1' and fields.get('Seccomp') == '2':
            found.append((pid, nspid, fields['NoNewPrivs'], fields['Seccomp'], args))
    except OSError: pass
print(f'renderer_callbacks={len(callback_pids)} callback_namespace_pids={callback_pids}')
remote_debug = any('--remote-debugging-port' in a or '--remote-debugging-pipe' in a for a in all_args)
print(f'remote_debugging_switch_present={remote_debug}')
if remote_debug: sys.exit(1)
for pid, nspid, nnp, seccomp, args in found:
    print(f'host_pid={pid} NSpid={" ".join(nspid)} NoNewPrivs={nnp} Seccomp={seccomp} argv={args[:120]}')
if not callback_pids or not found:
    print('FAIL could not correlate renderer callback with a seccomp-filtered host process', file=sys.stderr)
    sys.exit(1)
print(f'PASS renderer callback correlates with seccomp-filtered PID namespace process count={len(found)}')
print('PASS remote debugging disabled in process tree')
