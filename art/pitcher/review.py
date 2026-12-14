import moderngl as gl, numpy as np, subprocess as sp, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from scipy.spatial.transform import Rotation

d = (
    Path(sys.argv[2])
    if __name__ == "__main__" and sys.argv[1:2] == ["compare"]
    else Path("../../out/pitcher")
)
m = np.load(d / "skin.npz")
B = m["bind"]
v = m["v"]
f = m["f"]
axis = B[19] - B[13]
axis /= np.linalg.norm(axis)
inside = (v[:, 0] > 0.5) & ((v[:, :3] * [100, -100, 100] - B[13]) @ axis > -0.35)
f = f[~inside[f].all(1)]
j = np.fromfile(d / "wind.bin").reshape(-1, len(B), 7)
ctx = gl.create_standalone_context(backend="egl")
vert = """#version 330
in vec3 pos,nor; in vec2 data; in vec4 ids,w;
uniform mat4 bones[34];
uniform mat3 view;uniform vec3 center;uniform vec2 fit;
out vec3 norm,world;out vec2 info;
void main(){
 mat4 skin=bones[int(ids.x)]*w.x+bones[int(ids.y)]*w.y+bones[int(ids.z)]*w.z+bones[int(ids.w)]*w.w;
 vec3 p=(skin*vec4(pos,1.)).xyz;
 vec3 q=view*(p-center);
 gl_Position=vec4(q.xy*fit,-q.z*.23,1.);
 norm=view*mat3(skin)*nor;world=pos;info=data;
}"""


def code(s):
    return "#version 330\n" + Path(s).read_text()


b = ctx.program(
    vertex_shader=vert,
    fragment_shader=code("body.frag").replace("vec3(.69,.8,.86)", "vec3(.795,.534,.4)"),
)
g = ctx.program(vertex_shader=code("bg.vert"), fragment_shader=code("bg.frag"))
mesh = ctx.vertex_array(
    b,
    [
        (
            ctx.buffer(np.column_stack((v, m["ids"], m["w"])).astype("f").tobytes()),
            "3f 3f 2f 4f 4f",
            "pos",
            "nor",
            "data",
            "ids",
            "w",
        )
    ],
    ctx.buffer(f.tobytes()),
)
bg = ctx.vertex_array(g, [])
gear = np.load(d / "gear.npz")
props = ctx.program(vertex_shader=code("props.vert"), fragment_shader=code("props.frag"))
colors = np.array([list(bytes.fromhex(c)) for c in gear["colors"]]) / 255
items = []
for n, q in [("glove", "gf"), ("ball", "bf")]:
    meshdata = gear[n]
    buf = np.column_stack((meshdata[:, :6], colors[meshdata[:, 6].astype(int)])).astype("f")
    items.append(
        ctx.vertex_array(
            props,
            [(ctx.buffer(buf.tobytes()), "3f 3f 3f", "pos", "nor", "tint")],
            ctx.buffer(gear[q].astype("i").tobytes()),
        )
    )
gearFrames = gear["wind"]
movie = "movie" in sys.argv
comparison = __name__ == "__main__" and sys.argv[1:2] == ["compare"]
W, H = (1280, 720) if movie else (640, 562) if comparison else (544, 450)
fb = ctx.simple_framebuffer((W, H), components=3)
resolved = fb
fb = ctx.simple_framebuffer((W, H), components=3, samples=4)
fb.use()
ctx.enable(gl.DEPTH_TEST)


def render(i, angle, scale=1, center=(0, -0.72, 0.93), elev=0.085):
    r = j[i + 230]
    M = np.tile(np.eye(4), (len(B), 1, 1))
    D = np.diag([1.0, -1, 1])
    M[:, :3, :3] = D @ Rotation.from_quat(r[:, 3:]).as_matrix() @ D
    M[:, :3, 3] = (r[:, :3] @ D - np.einsum("nij,nj->ni", M[:, :3, :3], B @ D)) * 0.01
    a = np.deg2rad(angle)
    t = elev
    mat = np.array(
        [
            [np.cos(a), np.sin(a), 0],
            [-np.sin(a) * np.sin(t), np.cos(a) * np.sin(t), np.cos(t)],
            [np.sin(a) * np.cos(t), -np.cos(a) * np.cos(t), np.sin(t)],
        ],
        dtype="f",
    )
    for p in [b, g, props]:
        p["view"].write(mat.T.tobytes())
        p["fit"].value = (scale * H / W, scale)
        p["center"].value = center
    b["bones"].write(M.transpose(0, 2, 1).astype("f").tobytes())
    g["shoe"].write((r[[16, 28], :3] * [0.01, -0.01, 0.01]).astype("f").tobytes())
    fb.clear()
    bg.render(vertices=3)
    mesh.render()
    for k, item in enumerate(items):
        pose = gearFrames[i + 230, k]
        matrix = np.eye(4)
        matrix[:3] = D @ pose
        props["model"].write(matrix.T.astype("f").tobytes())
        item.render()
    ctx.copy_framebuffer(resolved, fb)
    return Image.frombytes("RGB", (W, H), resolved.read(components=3, alignment=1)).transpose(
        Image.Transpose.FLIP_TOP_BOTTOM
    )


if not movie and not comparison and __name__ == "__main__":
    sheet = Image.new("RGB", (W * 3, H * 3))
    for k, i in enumerate([-84, -40, -17, -8, -4, 0, 5, 20, 60]):
        im = render(i, float(sys.argv[1]), 0.89)
        ImageDraw.Draw(im).text((10, 10), str(i), fill="white")
        sheet.paste(im, (k % 3 * W, k // 3 * H))
    sheet.save(d / ("view" + sys.argv[1] + ".jpg"), quality=94)
if movie and __name__ == "__main__":

    def font(n, b=False):
        return ImageFont.truetype(
            "/usr/share/fonts/truetype/dejavu/DejaVuSans" + ("-Bold" if b else "") + ".ttf", n
        )

    fw, fs, fbold = font(16, True), font(16), font(23, True)
    c = "#f8b059"
    white = "#eff6ff"
    ice = "#abc5dc"
    proc = sp.Popen(
        [
            "ffmpeg",
            "-y",
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            "1280x720",
            "-r",
            "30",
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-threads",
            "3",
            "-preset",
            "veryfast",
            "-crf",
            "15",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            str(d / "BASE05-Uniform12-Delivery.mp4"),
        ],
        stdin=sp.PIPE,
    )
    for n, (angle, start, end, step, label) in enumerate(
        [
            (-87, -230, 60, 1, "Windup   /   Full speed"),
            (-72, -230, 60, 2, "Windup   /   Open side"),
            (8, -140, 60, 2, "Stretch   /   Plate"),
            (-108, -48, 36, 1, "Arm path   /   Release"),
            (-36, -100, 30, 1, "Torso   /   Waistband"),
            (8, -81, -9, 1, "Head turn   /   Plate"),
            (-46, -55, 46, 1, "Continuous   /   Three-quarter"),
        ]
    ):
        if n == 2:
            gearFrames = np.concatenate([gear["wind"][:90], gear["set"]])
            j = np.fromfile(d / "set.bin").reshape(-1, len(B), 7)
            j = np.concatenate([np.repeat(j[:1], 90, axis=0), j])
        steps = (
            np.rint(np.linspace(-230, 60, 88)).astype(int)
            if n == 0
            else sorted(set(range(start, end + 1, step)) | {-17})
        )
        for i in steps:
            center = (-0.16, -0.76, 0.78)
            scale = 0.748 if n == 2 else 0.77
            if n == 3:
                center = (-0.19, -0.84, 1.10)
                scale = 1.04
            if n == 4:
                center = (0.52 * j[i + 230, 1, :3] + 0.48 * j[i + 230, 6, :3]) * [0.01, -0.01, 0.01]
                scale = 2.0
            if n == 5:
                center = j[i + 230, 9, :3] * [0.01, -0.01, 0.01] - [0, 0, 0.064]
                scale = 3.85
            if n == 6:
                center = (-0.20, -0.83, 0.765)
                scale = 0.777
            im = render(i, angle, scale, center, 0.135)
            draw = ImageDraw.Draw(im, "RGBA")
            draw.rectangle((0, 648, W, H), fill=(7, 20, 35, 205))
            draw.text((35, 27), "CEDAR HOLLOW    /    BASE 05", font=fw, fill=c)
            draw.text((35, 53), label, font=fbold, fill=white)
            draw.text((1244, 28), "UNIFORM 12     /     RIG PREVIEW", font=fw, fill=ice, anchor="ra")
            event = max(
                (k, t)
                for k, t in [
                    (-230, "Windup"),
                    (-140, "Set" if n >= 2 else "Pivot"),
                    (-110, "Knee lift"),
                    (-68, "Drive"),
                    (-46, "Hand break"),
                    (-28, "Stride"),
                    (-17, "Foot plant"),
                    (-8, "Layback"),
                    (0, "Release"),
                    (5, "Follow-through"),
                    (36, "Recovery"),
                ]
                if i >= k
            )
            draw.text((36, 661), event[1], font=fw, fill=white)
            draw.text(
                (1244, 661),
                ("%+.3f s    /    %.1f×" % (i / 100, 0.30 * step if n else 1.0)),
                font=fs,
                fill=white,
                anchor="ra",
            )
            draw.rounded_rectangle((220, 670, 1040, 673), 1, fill="#406077")
            u = 220 + 820 * (i - start) / (end - start)
            draw.rounded_rectangle((220, 670, u, 673), 1, fill=c)
            for a in [-84, -46, -17, 0, 20]:
                if start <= a <= end:
                    x = 220 + 820 * (a - start) / (end - start)
                    draw.ellipse((x - 4, 667, x + 4, 675), fill=c if a <= i else ice)
            # Match the first five shots to the original timecodes. Label the
            # brief review stops and leave both new angles uninterrupted.
            hold = 1 <= n <= 4 and i in [-84, -17, 0, 20]
            if hold:
                draw.text((1244, 54), "FRAME HOLD", font=fw, fill=c, anchor="ra")
            for _ in range(10 if hold else 1):
                proc.stdin.write(im.tobytes())
            if i % 20 == 0:
                print(n, i, flush=True)
    proc.stdin.close()
    assert proc.wait() == 0

if comparison:
    # Render each source in its own process so the GPU context and buffers
    # cannot leak from one version to the other.
    destination = Path(sys.argv[3])
    destination.mkdir(parents=True, exist_ok=True)
    for name, start, end, angle, scale in [
        ("chin", -81, -10, 8, 4.9),
        ("arm", -55, 5, -108, 1.19),
        ("finish", -6, 43, 34, 1.47),
    ]:
        for t in range(start, end + 1):
            row = j[230 + t, :, :3] * [0.01, -0.01, 0.01]
            if name == "chin":
                center = row[9] - [0, 0, 0.04]
            elif name == "arm":
                center = 0.64 * row[6] + 0.36 * row[25] - [0, 0, 0.045]
            else:
                center = row[6] - [0, 0, 0.195]
            render(t, angle, scale, center, 0.135).save(
                destination / f"{name}-{t+230:03}.png", compress_level=1
            )
        print(name, flush=True)
