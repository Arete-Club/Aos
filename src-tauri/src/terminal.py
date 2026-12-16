"""Bridge a Docker exec stream to a controlling PTY entirely inside the container."""
import errno
import os
import pty
import select
import signal
import struct
import sys
import termios


def send(fd, data):
    while data:
        data = data[os.write(fd, data):]


def relay(master):
    pending = bytearray()
    while True:
        ready, _, _ = select.select([0, master], [], [])
        if 0 in ready:
            data = os.read(0, 16384)
            if not data:
                return
            pending.extend(data)
            while len(pending) >= 5:
                if pending[0] == ord("R"):
                    cols, rows = struct.unpack("!HH", pending[1:5])
                    termios.tcsetwinsize(master, (rows, cols))
                    del pending[:5]
                else:
                    length = int.from_bytes(pending[1:5])
                    if len(pending) < length + 5:
                        break
                    send(master, pending[5:5 + length])
                    del pending[:5 + length]
        if master in ready:
            data = os.read(master, 16384)
            if not data:
                return
            send(1, data)


pid, master = pty.fork()
if pid == 0:
    termios.tcsetwinsize(0, (int(sys.argv[2]), int(sys.argv[1])))
    signal.signal(signal.SIGPIPE, signal.SIG_DFL)
    os.execv("/bin/sh", ["/bin/sh", "-i"])

try:
    relay(master)
except OSError as error:
    if error.errno not in (errno.EIO, errno.EPIPE):
        raise
finally:
    # Closing a tab sends EOF on stdin even when a foreground job is running.
    try:
        foreground = os.tcgetpgrp(master)
        if foreground > 0 and foreground != pid:
            os.killpg(foreground, signal.SIGHUP)
    except OSError:
        pass
    os.close(master)
    try:
        os.kill(pid, signal.SIGHUP)
    except ProcessLookupError:
        pass
    os.waitpid(pid, 0)
