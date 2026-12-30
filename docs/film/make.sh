#!/bin/bash
# make.sh SHOTS PLAN SONG OUT: puts the film together from pictures of the real window (see README.md here).
set -euo pipefail
cd "$(dirname "$0")/../.."
shots=$1 plan=$2 song=$3 out=$4 start=122.4 length=59.6 frames=3576 parts=${PARTS:-6}
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
mkdir "$work/src"; cp docs/film/film.swift "$work/src/main.swift"; cp examples/vale/art/scene.swift "$work/src/"
swiftc -O "$work"/src/*.swift -o "$work/film"
pids=()
for i in $(seq 0 $((parts - 1))); do
  "$work/film" "$shots" "$plan" $((frames * i / parts)) $((frames * (i + 1) / parts)) |
    ffmpeg -v error -f rawvideo -pix_fmt bgra -s 1920x1080 -r 60 -i - -c:v libx264 -preset veryfast -crf 8 "$work/$i.mp4" & pids+=($!)
  echo "file '$work/$i.mp4'" >> "$work/parts"
done
for pid in "${pids[@]}"; do wait "$pid"; done
ffmpeg -v error -y -f concat -safe 0 -i "$work/parts" -ss $start -t $length -i "$song" -map 0:v -map 1:a -map_metadata -1 \
  -af "afade=in:d=0.5,afade=out:st=58.6:d=1" -c:v libx264 -preset slow -crf "${CRF:-23}" -pix_fmt yuv420p -c:a aac -b:a 160k -movflags +faststart "$out"
