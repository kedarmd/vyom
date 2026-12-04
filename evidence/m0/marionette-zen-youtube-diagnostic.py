#!/usr/bin/env python3
"""Bounded local Marionette probe for an isolated Zen YouTube diagnostic profile."""

import json
import socket
import sys
import time


PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 2828
DURATION = min(int(sys.argv[2]) if len(sys.argv) > 2 else 80, 80)


def read_packet(sock):
    length = bytearray()
    while True:
        byte = sock.recv(1)
        if not byte:
            raise EOFError("Marionette connection closed")
        if byte == b":":
            break
        length.extend(byte)
    remaining = int(length)
    packet = bytearray()
    while len(packet) < remaining:
        chunk = sock.recv(remaining - len(packet))
        if not chunk:
            raise EOFError("Marionette connection closed mid-packet")
        packet.extend(chunk)
    return json.loads(packet)


def send_command(sock, message_id, name, parameters):
    packet = json.dumps([0, message_id, name, parameters], separators=(",", ":")).encode()
    sock.sendall(str(len(packet)).encode() + b":" + packet)
    response = read_packet(sock)
    if response[0] != 1 or response[1] != message_id:
        raise RuntimeError(f"unexpected Marionette response: {response!r}")
    if response[2] is not None:
        return {"error": response[2]}
    return response[3]


def emit(record):
    print(json.dumps(record, separators=(",", ":")), flush=True)


def main():
    sock = socket.create_connection(("127.0.0.1", PORT), timeout=20)
    sock.settimeout(20)
    handshake = read_packet(sock)
    if handshake.get("applicationType") != "gecko":
        raise RuntimeError(f"unexpected Marionette handshake: {handshake!r}")
    emit({"kind": "zen_handshake", "protocol": handshake.get("marionetteProtocol")})
    session = send_command(
        sock,
        1,
        "WebDriver:NewSession",
        {"capabilities": {"alwaysMatch": {"browserName": "firefox"}}},
    )
    emit({
        "kind": "zen_session",
        "browser": session["capabilities"].get("browserName"),
        "version": session["capabilities"].get("browserVersion"),
        "profile": session["capabilities"].get("moz:profile"),
    })

    next_id = 2
    probe = """
      const v = document.querySelector('video');
      const player = document.getElementById('movie_player');
      const resources = performance.getEntriesByType('resource')
        .filter(e => e.name.includes('googlevideo.com/videoplayback'))
        .slice(-50)
        .map(e => ({host: 'googlevideo.com', status: e.responseStatus ?? null,
                   transferSize: e.transferSize, durationMs: Math.round(e.duration)}));
      return {
        url: location.origin + location.pathname,
        title: document.title,
        readyState: document.readyState,
        viewport: [innerWidth, innerHeight],
        focused: document.hasFocus(),
        playerState: player && player.getPlayerState ? player.getPlayerState() : null,
        video: v ? {
          paused: v.paused, currentTime: v.currentTime, duration: v.duration,
          readyState: v.readyState, networkState: v.networkState,
          buffered: Array.from({length: v.buffered.length}, (_, i) => [v.buffered.start(i), v.buffered.end(i)]),
          videoWidth: v.videoWidth, videoHeight: v.videoHeight,
          error: v.error && {code: v.error.code, message: v.error.message},
          decodedFrames: v.mozDecodedFrames ?? null,
          presentedFrames: v.mozPresentedFrames ?? null,
          droppedFrames: v.mozDroppedFrames ?? null,
          parsedFrames: v.mozParsedFrames ?? null,
        } : null,
        playButton: (() => { const e = document.querySelector("button[aria-label='Play']");
          if (!e) return null; const r = e.getBoundingClientRect();
          return {x: Math.round(r.x + r.width/2), y: Math.round(r.y + r.height/2),
                  width: Math.round(r.width), height: Math.round(r.height)}; })(),
        failedMedia: resources.filter(e => e.status === 0),
        mediaRequests: resources.length,
      };
    """

    before = send_command(sock, next_id, "WebDriver:ExecuteScript", {"script": probe, "args": []})["value"]
    next_id += 1
    emit({"kind": "zen_before_play", "state": before})
    if before.get("video") is None:
        raise RuntimeError("YouTube video element was not present")

    play_button = before.get("playButton")
    clicked = False
    if play_button and before["viewport"][0] > 0 and before["viewport"][1] > 0 and 0 <= play_button["x"] < before["viewport"][0] and 0 <= play_button["y"] < before["viewport"][1]:
        actions = [{
            "type": "pointer", "id": "mouse",
            "parameters": {"pointerType": "mouse"},
            "actions": [
                {"type": "pointerMove", "origin": "viewport", "x": play_button["x"], "y": play_button["y"]},
                {"type": "pointerDown", "button": 0},
                {"type": "pointerUp", "button": 0},
            ],
        }]
        click = send_command(sock, next_id, "WebDriver:PerformActions", {"actions": actions})
        next_id += 1
        emit({"kind": "zen_user_pointer_click", "result": click})
        clicked = not (isinstance(click, dict) and "error" in click)
    else:
        reason = "play button absent" if not play_button else "play button outside zero-sized/unusable viewport"
        emit({"kind": "zen_user_pointer_click", "result": "not attempted", "reason": reason})

    if not clicked:
        play_result = send_command(
            sock,
            next_id,
            "WebDriver:ExecuteAsyncScript",
            {"script": "const done=arguments[arguments.length-1]; const v=document.querySelector('video'); v.play().then(()=>done({ok:true})).catch(e=>done({ok:false,name:e.name,message:e.message}));", "args": []},
        )
        next_id += 1
        emit({"kind": "zen_programmatic_play_attempt", "result": play_result})
        clicked = not (
            isinstance(play_result, dict)
            and (
                "error" in play_result
                or ("value" in play_result and play_result["value"].get("ok") is False)
            )
        )

    started = time.monotonic()
    last = None
    while clicked and time.monotonic() - started < DURATION:
        state = send_command(sock, next_id, "WebDriver:ExecuteScript", {"script": probe, "args": []})["value"]
        next_id += 1
        emit({"kind": "zen_playback_sample", "elapsedSeconds": round(time.monotonic() - started, 1), "state": state})
        last = state
        time.sleep(1)

    if last is None:
        last = send_command(sock, next_id, "WebDriver:ExecuteScript", {"script": probe, "args": []})["value"]
        next_id += 1
    emit({"kind": "zen_after_play", "elapsedSeconds": round(time.monotonic() - started, 1), "state": last})
    sock.close()


if __name__ == "__main__":
    main()
