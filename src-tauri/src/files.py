"""Fixed file operations executed by isolated Python inside the workspace."""
import codecs
import json
import os
import stat
import sys


def kind(mode):
    if stat.S_ISDIR(mode):
        return "directory"
    if stat.S_ISREG(mode):
        return "file"
    if stat.S_ISLNK(mode):
        return "link"
    return "other"


def preview(parent, name):
    if not stat.S_ISREG(os.stat(name, dir_fd=parent, follow_symlinks=False).st_mode):
        raise ValueError("unsupported")
    fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent)
    with os.fdopen(fd, "rb") as source:
        if not stat.S_ISREG(os.fstat(fd).st_mode):
            raise ValueError("unsupported")
        data = source.read(65537)
    truncated = len(data) > 65536
    if b"\0" in data:
        raise ValueError("binary")
    try:
        text = codecs.getincrementaldecoder("utf8")().decode(data[:65536], final=not truncated)
    except UnicodeDecodeError:
        raise ValueError("binary") from None
    return {"text": text, "truncated": truncated}


def request(operation, path):
    flags = os.O_DIRECTORY | os.O_NOFOLLOW | os.O_RDONLY
    parent = os.open("/workspace", flags)
    directories = path if operation == "list" else path[:-1]
    for part in directories:
        child = os.open(part, flags, dir_fd=parent)
        os.close(parent)
        parent = child
    if operation == "list":
        entries = []
        with os.scandir(parent) as items:
            for item in items:
                try:
                    info = item.stat(follow_symlinks=False)
                except FileNotFoundError:
                    continue
                entries.append(dict(name=item.name, kind=kind(info.st_mode), size=info.st_size))
        return sorted(entries, key=lambda e: (e["kind"] != "directory", e["name"].casefold()))
    name = path[-1]
    if operation == "directory":
        os.mkdir(name, dir_fd=parent)
    elif operation == "file":
        os.close(os.open(name, os.O_CREAT | os.O_EXCL | os.O_WRONLY | os.O_NOFOLLOW, 0o644, dir_fd=parent))
    elif operation == "preview":
        return preview(parent, name)
    else:
        raise ValueError("unsupported")


try:
    result = {"data": request(sys.argv[1], json.loads(sys.argv[2]))}
except FileExistsError:
    result = {"error": "duplicate"}
except FileNotFoundError:
    result = {"error": "missing"}
except PermissionError:
    result = {"error": "permission"}
except OSError:
    result = {"error": "unavailable"}
except ValueError as error:
    result = {"error": str(error)}
print(json.dumps(result))
