"""Rank pairs of source files by shared lines, with source anchors."""

import argparse
import os
from pathlib import Path

ELIXIR = {".ex", ".exs", ".heex"}
DEFAULT_EXTENSIONS = ELIXIR | {
    ".c", ".cc", ".cpp", ".cs", ".go", ".h", ".hpp", ".java", ".kt", ".rs", ".scala", ".swift",
    ".clj", ".dart", ".erl", ".fs", ".hs", ".lua", ".ml", ".php", ".py", ".rb", ".sh", ".sql",
    ".cjs", ".css", ".html", ".js", ".jsx", ".mjs", ".svelte", ".ts", ".tsx", ".vue",
}
SKIP_DIRS = {".git", ".context", ".venv", "__pycache__", "_build", "deps", "node_modules", "vendor"}


def lines(path):
    elixir = path.suffix.lower() in ELIXIR
    doc = False
    for number, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not elixir:
            if line:
                yield number, line
        elif doc:
            doc = line != '"""'
        elif line.startswith(("@doc ", "@moduledoc ", "@typedoc ")):
            doc = line.endswith('"""')
        elif line and not line.startswith(("#", "alias ", "import ", "use ")):
            yield number, line


def matches(paths, size):
    """Join consecutive matching windows against their first occurrence."""
    seen = {}
    runs = []
    for path in sorted(set(paths)):
        rows = list(lines(path))
        previous = {}
        for i in range(len(rows) - size + 1):
            window = tuple(text for _, text in rows[i:i + size])
            origin, start, number = seen.setdefault(window, (path, i, rows[i][0]))
            if origin == path:
                continue
            key = origin, start - i
            end, index = previous.get(key, (-2, None))
            if end == i - 1:
                count, left, right = runs[index]
                runs[index] = count + 1, left, right
            else:
                index = len(runs)
                runs.append((size, f"{origin}:{number}", f"{path}:{rows[i][0]}"))
            previous[key] = i, index
    return sorted(runs, key=lambda run: (-run[0], run[1], run[2]))


def sources(path, extensions=DEFAULT_EXTENSIONS):
    if path.is_file():
        yield path
    elif path.is_dir():
        for root, dirs, names in os.walk(path):
            dirs[:] = [name for name in dirs if name not in SKIP_DIRS]
            for name in names:
                file = Path(root) / name
                if file.suffix.lower() in extensions and file.is_file():
                    yield file
    else:
        raise FileNotFoundError(path)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", type=Path, nargs="+")
    parser.add_argument("--ext", action="append", help="Directory extension to scan, e.g. --ext ts --ext tsx")
    parser.add_argument("--lines", type=int, default=10)
    parser.add_argument("--limit", type=int, default=30)
    args = parser.parse_args()
    if args.lines < 2 or args.limit < 1:
        parser.error("--lines must be >= 2 and --limit must be positive")
    extensions = {"." + ext.lower().lstrip(".") for ext in args.ext} if args.ext else DEFAULT_EXTENSIONS
    files = (file for path in args.paths for file in sources(path, extensions))
    for match in matches(files, args.lines)[:args.limit]:
        print(*match, sep="\t")
