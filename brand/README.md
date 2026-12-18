# Diometra artwork

[Kerameikos](https://github.com/sebastian-software/kerameikos) maintains the source drawings,
prompts, photo originals and vector master files in `marks/diometra/`. The website
uses the detailed medallion at the top and the compact drawing when scrolled.
The inspector, extension and favicon use the compact drawing with its paper disc.

To refresh these files from a Kerameikos checkout, set `K` to its root, then run
the following from the Diometra root with Bash, ImageMagick and cwebp installed.

```bash
src="$K/marks/diometra"
cp "$src"/mark{,-small}-on-dark.svg "$K/CinzelHellenic-Regular.woff2" brand/
cp "$K/OFL.txt" LICENSES/CinzelHellenic-OFL.txt
for size in 16 48 128; do
  magick "$src/icons/icon-512.png" -resize "${size}x${size}" -strip "PNG32:brand/icon$size.png"
done
cwebp -q 82 -resize 1800 0 "$src/photos/action.jpg" -o site/photos/action.webp
cwebp -q 80 -resize 800 0 "$src/photos/detail.jpg" -o site/photos/detail.webp
cwebp -q 80 -resize 1720 0 "$src/photos/chapter.jpg" -o site/photos/chapter.webp
```

The site build embeds these local files and the [font license](../LICENSES/CinzelHellenic-OFL.txt)
so the single HTML file also works offline.
