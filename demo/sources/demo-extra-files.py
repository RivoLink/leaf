"""Extra files: leaf also opens code and text files."""

from pathlib import Path


def markdown_files(folder: str) -> list[Path]:
    # Code files get syntax highlighting
    return sorted(Path(folder).glob("*.md"))


for number, path in enumerate(markdown_files("."), start=1):
    print(f"{number}. {path.name}")
