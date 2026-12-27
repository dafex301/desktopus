"""Makes the pictures of the website small. See native/scene/examples/pictures.rs. Needs Pillow."""
import sys
from pathlib import Path
from PIL import Image

to = Path(__file__).parent / "pictures"
for file in sorted(Path(sys.argv[1]).glob("*.png")):
    Image.open(file).save(to / f"{file.stem}.webp", quality=84, method=6)
