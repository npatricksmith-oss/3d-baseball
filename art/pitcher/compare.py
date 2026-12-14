"""Compare the stored Uniform 11 and Uniform 12 outputs at identical times."""

from pathlib import Path
import subprocess
import sys
import tempfile
from PIL import Image, ImageDraw, ImageFont

OUTPUT = Path("../../out/pitcher")
NAVY = "#091827"
ICE = "#dce9f6"
AMBER = "#ffb959"


def font(size, bold=True):
    face = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
    return ImageFont.truetype("/usr/share/fonts/truetype/dejavu/" + face, size)


def assemble(before, after):
    file = OUTPUT / "BASE05-Uniform12-Comparison.mp4"
    heading, label, detail = font(24), font(19), font(18, False)
    with subprocess.Popen(
        [
            "ffmpeg",
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            "1280x720",
            "-r",
            "24",
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-threads",
            "2",
            "-preset",
            "veryfast",
            "-crf",
            "15",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            str(file),
        ],
        stdin=subprocess.PIPE,
    ) as encoder:
        for code, title in [
            ("chin", "Chin and neck"),
            ("arm", "Throwing arm"),
            ("finish", "Follow-through"),
        ]:
            for source in sorted(before.glob(code + "-*.png")):
                t = int(source.stem.split("-")[1]) - 230
                frame = Image.new("RGB", (1280, 720), NAVY)
                draw = ImageDraw.Draw(frame)
                for x, folder, text, color in [
                    (0, before, "Before   /   Uniform 11", ICE),
                    (640, after, "Revised   /   Uniform 12", AMBER),
                ]:
                    frame.paste(Image.open(folder / source.name), (x, 80))
                    draw.text((x + 28, 40), text, fill=color, font=heading, anchor="lm")
                draw.line([(639, 0), (639, 642)], fill=NAVY, width=3)
                draw.text((28, 681), title, font=label, fill=ICE, anchor="lm")
                draw.text((640, 681), "0.24× speed", font=detail, fill=ICE, anchor="mm")
                when = "Release" if t == 0 else f'{abs(t)*10} ms {"before" if t<0 else "after"} release'
                draw.text((1252, 681), when, font=detail, fill=AMBER, anchor="rm")
                encoder.stdin.write(frame.tobytes())
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError("Failed to encode comparison")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Usage: python compare.py <Uniform 11 output directory>")
    with tempfile.TemporaryDirectory() as work:
        panels = [Path(work) / n for n in ["before", "after"]]
        for source, panel in zip([sys.argv[1], OUTPUT], panels):
            subprocess.run([sys.executable, "review.py", "compare", source, panel], check=True)
        assemble(*panels)
