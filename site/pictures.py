"""Makes the pictures of the website small. See native/scene/examples/pictures.rs. Needs Pillow."""
import sys
from pathlib import Path
from PIL import Image

VIEWS = 13
to = Path(__file__).parent / "pictures"
for file in sorted(Path(sys.argv[1]).glob("*.png")):
    row = Image.open(file)
    w = row.width // VIEWS
    row.crop((w * (VIEWS // 2), 0, w * (VIEWS // 2 + 1), row.height)).save(to / f"{file.stem}.webp", quality=84, method=6)
    row.resize((row.width * 3 // 4, row.height * 3 // 4), Image.LANCZOS).save(to / f"{file.stem}-turn.webp", quality=70, alpha_quality=80, method=4)
