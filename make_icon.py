from PIL import Image, ImageDraw
import os

S = 1024
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
m = S // 16

# dark rounded square
d.rounded_rectangle([m, m, S - m, S - m], radius=S // 4, fill=(14, 15, 20, 255))

# green ring + dark inner disc
c = S // 2
rr = int(S * 0.36)
w = int(S * 0.075)
d.ellipse([c - rr, c - rr, c + rr, c + rr], outline=(27, 217, 106, 255), width=w)
inner = int(S * 0.30)
d.ellipse([c - inner, c - inner, c + inner, c + inner], fill=(17, 30, 23, 255))


def bar(x0, y0, x1, y1):
    d.rounded_rectangle(
        [x0, y0, x1, y1],
        radius=(y1 - y0) // 3,
        fill=(238, 244, 240, 255),
    )


bar(int(S * 0.37), int(S * 0.29), int(S * 0.46), int(S * 0.71))
bar(int(S * 0.37), int(S * 0.29), int(S * 0.69), int(S * 0.40))
bar(int(S * 0.37), int(S * 0.48), int(S * 0.61), int(S * 0.59))

img = img.resize((256, 256), Image.LANCZOS)
os.makedirs("assets", exist_ok=True)
img.save(
    "assets/ferrum.ico",
    sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
)
print("saved", os.path.getsize("assets/ferrum.ico"), "bytes")
