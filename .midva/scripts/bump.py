"""Update only Stasher's stable version, keeping dependency versions locked."""

import re
import sys
from pathlib import Path


def bump(version, level):
    parts = [int(n) for n in version.split(".")]
    index = ("major", "minor", "patch").index(level)
    parts[index] += 1
    parts[index + 1:] = [0] * (2 - index)
    return ".".join(map(str, parts))


def update(level):
    files = [Path("Cargo.toml"), Path("Cargo.lock")]
    pattern = re.compile(r'(?m)^name = "stasher"\nversion = "(\d+\.\d+\.\d+)"$')
    sources = [path.read_text() for path in files]
    versions = [pattern.findall(source) for source in sources]
    if len(versions[0]) != 1 or versions[0] != versions[1]:
        sys.exit("Expected one matching stable Stasher version in Cargo.toml and Cargo.lock")
    old = versions[0][0]
    new = bump(old, level)
    for path, source in zip(files, sources):
        path.write_text(pattern.sub(lambda m: m[0].replace(old, new), source))
    return new


if __name__ == "__main__":
    print(update(sys.argv[1]))
