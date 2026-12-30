"""Takes the last version of every file out of a memory, without the program.

    python restore.py "D:\\File Memory" "D:\\Restored"

It needs only Python, so your files never depend on this project. Versions of a certain day:

    python restore.py "D:\\File Memory" "D:\\Restored" 2026-12-29
"""

import datetime
import json
import pathlib
import re
import struct
import sys
import zlib

NAME = re.compile(r"(\d+)-(\d+)\.(\d+)\.fmem")


def main(store: str, target: str, day: str = "9999-12-30") -> None:
    until = datetime.date.fromisoformat(day) + datetime.timedelta(days=1)
    files = []
    for path in pathlib.Path(store).iterdir():
        if match := NAME.fullmatch(path.name):
            first, last, turn = map(int, match.groups())
            files.append((first, -last, -turn, path))
    pieces, events, end = {}, {}, 0
    for first, last, _, path in sorted(files):
        if -last <= end:
            continue  # It was joined to the one before.
        end = -last
        with path.open("rb") as file:
            file.seek(-56, 2)
            start, length = struct.unpack("<QQ", file.read(16))
            file.seek(start)
            content = json.loads(zlib.decompress(file.read(length), -15))
        for hash_, start, stored, raw in content["pieces"]:
            pieces[hash_] = (path, start, stored, raw)
        for event in content["events"]:
            events[event["id"]] = event
    state = {}
    for _, event in sorted(events.items()):
        when = datetime.datetime.fromtimestamp(event["time"] / 1000).date()
        if when < until and event["what"] in ("saved", "gone"):
            state[event["path"]] = event
    count = 0
    for path, event in state.items():
        if event["what"] == "gone":
            continue
        out = pathlib.Path(target, *[re.sub(r"[:?*\"<>|]", "", part) for part in re.split(r"[\\/]", path) if part])
        out.parent.mkdir(parents=True, exist_ok=True)
        with out.open("wb") as file:
            for hash_ in event["pieces"]:
                source, start, stored, raw = pieces[hash_]
                with source.open("rb") as packed:
                    packed.seek(start)
                    data = packed.read(stored)
                file.write(data if stored == raw else zlib.decompress(data, -15))
        count += 1
    print(f"{count} files are in {target}")


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    main(*sys.argv[1:])
