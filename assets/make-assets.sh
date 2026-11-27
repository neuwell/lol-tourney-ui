#!/usr/bin/env bash
# Makes the OBS assets in this folder (assets/), in the champion select scene's look
# (app/src/css/draft.css): the dark base with blue glowing from the left and
# red from the right, and gold lines.
#
#   replay-background.png  1920x1080; REPLAY on top, a gold 16:9 frame
#                          (192,150, 1536x864) for the replay to sit in
#   stinger.webm           1.2 s at 60 fps, VP9 with alpha: a blue panel
#                          and a red one close in from the sides (covering
#                          the screen from 0.43 s to 0.73 s, a gold diamond
#                          on the seam) and open again
#
# Needs ImageMagick 7 (magick), ffmpeg with libvpx-vp9 and curl (for the
# Cinzel font, SIL OFL). Run it from anywhere: assets/make-assets.sh
set -euo pipefail

out=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
font="$work/Cinzel.ttf"
curl -sfL -o "$font" "https://github.com/google/fonts/raw/main/ofl/cinzel/Cinzel%5Bwght%5D.ttf"
mkdir -p "$out" "$work/frames"

# The base: as .draft-stage in src/css/draft.css.
magick -size 1920x1080 xc:'#1c1d22' \
  \( -size 1920x1080 -define gradient:center=0,594 -define gradient:radii=1300,820 radial-gradient:'rgba(79,151,240,0.22)-rgba(79,151,240,0)' \) -composite \
  \( -size 1920x1080 -define gradient:center=1920,594 -define gradient:radii=1300,820 radial-gradient:'rgba(236,80,104,0.22)-rgba(236,80,104,0)' \) -composite \
  "$work/base.png"

corners=(-draw 'line 182,140 222,140' -draw 'line 182,140 182,180' -draw 'line 1738,140 1698,140' -draw 'line 1738,140 1738,180'
  -draw 'line 182,1024 222,1024' -draw 'line 182,1024 182,984' -draw 'line 1738,1024 1698,1024' -draw 'line 1738,1024 1738,984')
magick "$work/base.png" \
  -fill 'rgba(0,0,0,0.28)' -draw 'rectangle 0,0 1920,120' \
  -stroke 'rgba(217,189,130,0.38)' -strokewidth 1 -draw 'line 0,120 1920,120' \
  -stroke none -fill white -font "$font" -pointsize 56 -kerning 16 -gravity center -annotate +0-480 'REPLAY' \
  -gravity northwest -fill '#121318' -draw 'rectangle 192,150 1728,1014' \
  -fill none -stroke 'rgba(217,189,130,0.55)' -strokewidth 2 -draw 'rectangle 190,148 1730,1016' \
  -stroke '#d9bd82' -strokewidth 4 "${corners[@]}" \
  -stroke none -fill 'rgba(79,151,240,0.9)' -draw 'rectangle 120,40 128,80' -fill 'rgba(236,80,104,0.9)' -draw 'rectangle 1792,40 1800,80' \
  "$out/replay-background.png"

# The two panels, meeting on a slanted seam, each with a gold leading edge.
seam='line 1100,0 820,1080'
magick -size 1920x1080 xc:'#17181d' \( -size 1920x1080 -define gradient:center=200,540 -define gradient:radii=1400,900 radial-gradient:'rgba(79,151,240,0.45)-rgba(79,151,240,0)' \) -composite \
  \( -size 1920x1080 xc:none -fill white -draw 'polygon 0,0 1100,0 820,1080 0,1080' \) -alpha off -compose CopyOpacity -composite -compose over \
  -fill none -stroke '#d9bd82' -strokewidth 5 -draw "$seam" "$work/L.png"
magick -size 1920x1080 xc:'#1d1719' \( -size 1920x1080 -define gradient:center=1720,540 -define gradient:radii=1400,900 radial-gradient:'rgba(236,80,104,0.45)-rgba(236,80,104,0)' \) -composite \
  \( -size 1920x1080 xc:none -fill white -draw 'polygon 1100,0 1920,0 1920,1080 820,1080' \) -alpha off -compose CopyOpacity -composite -compose over \
  -fill none -stroke '#d9bd82' -strokewidth 5 -draw "$seam" "$work/R.png"
# The diamond on the seam while the screen is covered.
magick -size 1920x1080 xc:none -fill '#d9bd82' -draw 'polygon 960,470 1030,540 960,610 890,540' -fill '#17181d' -draw 'polygon 960,492 1008,540 960,588 912,540' \
  -fill '#d9bd82' -draw 'polygon 960,515 985,540 960,565 935,540' \
  -stroke 'rgba(217,189,130,0.8)' -strokewidth 2 -draw 'line 560,540 870,540' -draw 'line 1050,540 1360,540' "$work/emblem.png"

# 72 frames: in (0-26, ease out), covered (26-44), out (44-71, ease in).
python3 - > "$work/plan.txt" <<'PY'
D = 1150
for i in range(72):
    if i <= 26:
        off = -((1 - i / 26) ** 3) * D  # ease out: 1 - (1 - t)^3 of the way in
    elif i <= 44:
        off = 0
    else:
        off = -((i - 44) / 27) ** 3 * D
    a = 0 if i < 20 else min(1, (i - 20) / 8) if i < 44 else max(0, 1 - (i - 44) / 6)
    print(i, int(round(off)), round(a, 3))
PY
while read -r i off a; do
  magick -size 1920x1080 xc:none \
    "$work/L.png" -geometry "$(printf '%+d+0' "$off")" -composite \
    "$work/R.png" -geometry "$(printf '%+d+0' $((-off)))" -composite \
    \( "$work/emblem.png" -channel A -evaluate multiply "$a" +channel \) -composite \
    "$work/frames/f$(printf %03d "$i").png"
done < "$work/plan.txt"
ffmpeg -y -loglevel error -framerate 60 -i "$work/frames/f%03d.png" \
  -c:v libvpx-vp9 -pix_fmt yuva420p -b:v 6M -auto-alt-ref 0 -metadata:s:v:0 alpha_mode=1 "$out/stinger.webm"
echo "made $out/replay-background.png and $out/stinger.webm"
