"""Makes every icon file from the pictures as they were supplied, each a ring on an opaque
black square: assets/icon/source.webp for the editor, and assets/icon/cli-source.webp, the
Nahobeeho, for the command-line tool. Needs Python 3 and Pillow. Run from the repository root
after changing a source; the results are committed.

- The black around the ring is made transparent, and the glow fades out into it instead of
  sitting on a black square. Everything inside the ring stays opaque, dark blue included.
- At 16 and 24 pixels the picture is a blur, so those sizes are a simpler drawing in the same
  colours: the ring and a floppy disk for the editor, and the ring and a prompt for the
  command-line tool.
"""

from PIL import Image, ImageChops, ImageDraw

# Background is anything darker than this (in its brightest channel) that can be reached
# from the edge of the picture without crossing anything brighter. The ring is near white,
# so the fill stops at it.
THRESHOLD = 150
# Each picture's ring, in its pixels: its centre and a radius just inside its outer edge.
# Inside it everything stays opaque, since the ring has gaps where the hair crosses it and
# the background would otherwise run in.
# The colours of the source: its navy fill, the ring's blue, and the white of the glyphs.
NAVY = (2, 10, 70)
BLUE = (40, 100, 255)
WHITE = (238, 242, 255)


def cut_out(src: Image.Image, centre: tuple, radius: int) -> Image.Image:
    rgb = src.convert("RGB")
    r, g, b = rgb.split()
    bright = ImageChops.lighter(ImageChops.lighter(r, g), b)
    # 255 where dark enough to be background, 0 elsewhere; the fill marks what the edge reaches.
    reach = bright.point(lambda v: 255 if v < THRESHOLD else 0)
    w, h = reach.size
    edge = [(x, y) for x in range(w) for y in (0, h - 1)]
    edge += [(x, y) for y in range(h) for x in (0, w - 1)]
    for xy in edge:
        if reach.getpixel(xy) == 255:
            ImageDraw.floodfill(reach, xy, 128)
    background = reach.point(lambda v: 255 if v == 128 else 0)
    cx, cy = centre
    disc = (cx - radius, cy - radius, cx + radius, cy + radius)
    ImageDraw.Draw(background).ellipse(disc, fill=0)

    # In the background, opacity follows brightness, and colour is divided by it, so the glow
    # over a light desktop looks as it does over black.
    fade = bright.point(lambda v: min(255, v * 255 // THRESHOLD))
    alpha = Image.composite(fade, Image.new("L", (w, h), 255), background)
    out = []
    for (cr, cg, cb), a in zip(rgb.get_flattened_data(), alpha.get_flattened_data()):
        if 0 < a < 255:
            out.append(tuple(min(255, c * 255 // a) for c in (cr, cg, cb)) + (a,))
        else:
            out.append((cr, cg, cb, a))
    result = Image.new("RGBA", (w, h))
    result.putdata(out)
    return result


def small(size: int) -> Image.Image:
    """The editor's: the ring and a floppy disk, drawn large and scaled down."""
    s = 512
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.ellipse((8, 8, s - 8, s - 8), fill=NAVY, outline=BLUE, width=44)
    # The disk: a square with its top-right corner cut off.
    x0, y0, x1, y1, cut = 128, 128, 384, 384, 56
    d.polygon([(x0, y0), (x1 - cut, y0), (x1, y0 + cut), (x1, y1), (x0, y1)], fill=WHITE)
    # The shutter at the top and the label at the bottom, in the navy.
    d.rectangle((176, y0, 312, 214), fill=NAVY)
    d.rectangle((262, 140, 296, 202), fill=WHITE)
    d.rectangle((168, 270, 344, y1 - 34), fill=NAVY)
    return im.resize((size, size), Image.LANCZOS)


# The command-line tool's colours: the Nahobeeho's navy and its ring's bright blue.
CLI_NAVY = (4, 8, 60)
CLI_BLUE = (30, 150, 255)


def small_cli(size: int) -> Image.Image:
    """The command-line tool's: the ring and a prompt, >_, drawn large and scaled down."""
    s = 512
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.ellipse((8, 8, s - 8, s - 8), fill=CLI_NAVY, outline=CLI_BLUE, width=44)
    d.line([(140, 170), (250, 256), (140, 342)], fill=WHITE, width=56, joint="curve")
    d.rectangle((272, 318, 380, 370), fill=WHITE)
    return im.resize((size, size), Image.LANCZOS)


def save(master: Image.Image, small_fn, png: str | None, ico: str) -> None:
    sizes = {n: master.resize((n, n), Image.LANCZOS) for n in (32, 48, 64, 128, 256)}
    sizes.update({n: small_fn(n) for n in (16, 24)})
    if png:
        sizes[256].save(png, optimize=True)
    # The Windows program's icon, each size as drawn above.
    order = sorted(sizes)
    sizes[256].save(
        ico,
        format="ICO",
        sizes=[(n, n) for n in order],
        append_images=[sizes[n] for n in order if n != 256],
    )


def main() -> None:
    # The editor: its window's icon and the README's picture, and its Windows icon.
    editor = cut_out(Image.open("assets/icon/source.webp"), (635, 614), 525)
    save(editor, small, "assets/icon/icon.png", "assets/icon/icon.ico")
    # The command-line tool: only a Windows icon, as it has no window. Its ring, measured by
    # where the bright edge is at 180 angles round it, is centred at (624, 608), 575 out.
    cli = cut_out(Image.open("assets/icon/cli-source.webp"), (624, 608), 555)
    save(cli, small_cli, None, "assets/icon/cli.ico")


if __name__ == "__main__":
    main()
