#!/usr/bin/env python3
"""Copy locally supplied UI assets into assets/. Nothing is downloaded.

Usage:
  python3 tools/prepare_assets.py /path/to/EA05_Body.ttf /path/to/EA05_Title.ttf /path/to/background.png

Pillow is required to convert the PNG into the raw RGBA file used by the build.
"""

from pathlib import Path
import shutil
import sys

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
SIZE = (1280, 720)


def copy_file(source, destination):
    source = Path(source).expanduser().resolve()
    if not source.is_file():
        raise SystemExit("Missing local file: " + str(source))
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, destination)


def main():
    if len(sys.argv) != 4:
        raise SystemExit(
            "Usage: prepare_assets.py BODY_TTF TITLE_TTF BACKGROUND_PNG"
        )

    body, title, background = (Path(arg).expanduser().resolve() for arg in sys.argv[1:])
    for path in (body, title, background):
        if not path.is_file():
            raise SystemExit("Missing local file: " + str(path))

    ASSETS.mkdir(parents=True, exist_ok=True)
    copy_file(body, ASSETS / "fnr3_body.ttf")
    copy_file(title, ASSETS / "fnr3_title.ttf")

    try:
        from PIL import Image
    except ImportError as error:
        raise SystemExit("Pillow is required for PNG conversion: " + str(error))

    with Image.open(background) as image:
        image = image.convert("RGBA").resize(SIZE, Image.LANCZOS)
        (ASSETS / "fnr3_menu_bg.rgba").write_bytes(image.tobytes())

    print("UI assets prepared in " + str(ASSETS))
    print("No game data was downloaded or generated.")


if __name__ == "__main__":
    main()
