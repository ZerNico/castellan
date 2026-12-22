"""Plays humantouch gestures on a device through a running touchd daemon.

    python prototype/inject.py PROFILE tap X Y
    python prototype/inject.py PROFILE drag X0 Y0 X1 Y1
    python prototype/inject.py PROFILE pinch CX CY ZOOM
    python prototype/inject.py PROFILE hold X Y SECONDS

touchd must be started before the game (see crates/touchd).
"""

import os
import subprocess
import sys

ADB = os.path.expanduser("~/Library/Android/sdk/platform-tools/adb")
HUMANTOUCH = os.path.join(os.path.dirname(__file__), "..", "target", "release", "humantouch")
FIFO = "/data/local/tmp/touch.fifo"
HEIGHT = 720


class Device:
    def __init__(self, profile, serial=None):
        self.profile = profile
        env = dict(os.environ, **({"ANDROID_SERIAL": serial} if serial else {}))
        self.p = subprocess.Popen([ADB, "shell", f"su 0 sh -c 'cat > {FIFO}'"], stdin=subprocess.PIPE, text=True, env=env)

    def play(self, *gesture):
        frames = subprocess.run([HUMANTOUCH, "gen", self.profile, str(HEIGHT), *map(str, gesture)], capture_output=True, text=True, check=True).stdout
        self.p.stdin.write(frames + "end\n")
        self.p.stdin.flush()

    def close(self):
        self.p.stdin.close()
        self.p.wait()


if __name__ == "__main__":
    dev = Device(sys.argv[1])
    dev.play(*sys.argv[2:])
    dev.close()
