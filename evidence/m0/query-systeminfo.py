#!/usr/bin/env python3
"""Query Chromium's local browser-target SystemInfo.getProcessInfo without dependencies."""
import base64
import json
import secrets
import socket
import sys
import urllib.parse
import urllib.request


def read_exact(sock, size):
    data = bytearray()
    while len(data) < size:
        part = sock.recv(size - len(data))
        if not part:
            raise EOFError("DevTools WebSocket closed")
        data.extend(part)
    return bytes(data)


def read_frame(sock):
    first, second = read_exact(sock, 2)
    opcode = first & 0x0F
    length = second & 0x7F
    if length == 126:
        length = int.from_bytes(read_exact(sock, 2), "big")
    elif length == 127:
        length = int.from_bytes(read_exact(sock, 8), "big")
    mask = read_exact(sock, 4) if second & 0x80 else None
    payload = bytearray(read_exact(sock, length))
    if mask:
        payload = bytearray(b ^ mask[i % 4] for i, b in enumerate(payload))
    return opcode, bytes(payload)


def send_text(sock, message):
    payload = message.encode()
    mask = secrets.token_bytes(4)
    size = len(payload)
    if size < 126:
        header = bytes((0x81, 0x80 | size))
    elif size < 65536:
        header = bytes((0x81, 0xFE)) + size.to_bytes(2, "big")
    else:
        header = bytes((0x81, 0xFF)) + size.to_bytes(8, "big")
    sock.sendall(header + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(payload)))


def main():
    argument = sys.argv[1] if len(sys.argv) > 1 else "9223"
    version = {}
    if argument.startswith("ws://"):
        ws_url = argument
    else:
        port = int(argument)
        endpoint = f"http://127.0.0.1:{port}/json/version"
        with urllib.request.urlopen(endpoint, timeout=5) as response:
            version = json.load(response)
        ws_url = version["webSocketDebuggerUrl"]
    parsed = urllib.parse.urlsplit(ws_url)
    port = parsed.port or 80
    path = parsed.path
    key = base64.b64encode(secrets.token_bytes(16)).decode()
    with socket.create_connection(("127.0.0.1", port), timeout=5) as sock:
        sock.settimeout(10)
        sock.sendall((f"GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n"
                      f"Upgrade: websocket\r\nConnection: Upgrade\r\n"
                      f"Origin: http://127.0.0.1:{port}\r\n"
                      f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
        handshake = bytearray()
        while not handshake.endswith(b"\r\n\r\n"):
            handshake.extend(sock.recv(1))
        if not handshake.startswith(b"HTTP/1.1 101"):
            raise RuntimeError(handshake.decode(errors="replace"))
        send_text(sock, json.dumps({"id": 1, "method": "SystemInfo.getProcessInfo", "params": {}}))
        while True:
            opcode, data = read_frame(sock)
            if opcode == 0x9:
                mask = secrets.token_bytes(4)
                sock.sendall(bytes((0x8A, 0x80 | len(data))) + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(data)))
                continue
            if opcode == 0x1:
                message = json.loads(data)
                if message.get("id") == 1:
                    break
    processes = message.get("result", {}).get("processInfo", [])
    output = {
        "method": "SystemInfo.getProcessInfo",
        "browser_product": version.get("Browser"),
        "reported_processes": [
            {"type": p.get("type"), "processId": p.get("id", p.get("processId", p.get("pid"))), "cpuTime": p.get("cpuTime")}
            for p in processes
        ],
        "renderer_process_ids": sorted(
            (p.get("id", p.get("processId", p.get("pid"))) for p in processes if p.get("type") == "renderer" and p.get("id", p.get("processId", p.get("pid"))) is not None),
            key=str,
        ),
        "raw_process_info": processes,
        "callback_namespace_pid": 1,
        "callback_host_pid_correlated": False,
        "note": "SystemInfo reports Chromium renderer host PIDs. The sandboxed CEF callback still reports namespace-local PID 1; this query does not by itself map a callback to one renderer process."
    }
    result = json.dumps(output, indent=2) + "\n"
    if len(sys.argv) > 2:
        with open(sys.argv[2], "w", encoding="utf-8") as f:
            f.write(result)
    print(result, end="")


if __name__ == "__main__":
    main()
