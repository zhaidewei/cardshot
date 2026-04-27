# cardshot

Screenshot every HTML element matching a CSS selector to its own PNG. Defaults are tuned for 小红书 / Xiaohongshu carousel posts (1080×1440 @2x).

Built because no off-the-shelf CLI does *exactly* this:

| Tool             | Multi-image from one HTML?       | Trade-off                        |
|------------------|----------------------------------|----------------------------------|
| `playwright` / `puppeteer` | Yes, but write code each time | Heavyweight, ~150MB Chromium download |
| `shot-scraper`   | Loop with `:nth-child(N)`        | New browser per call → ~30s for 8 cards |
| `decktape`       | Only reveal.js / impress.js      | PDF output, needs conversion     |
| `marp-cli`       | Yes, if you author in Marp md    | Constrained to Marp DSL          |
| `cardshot`       | **Yes, any HTML, ~14s for 8**    | **Reuses your system Chrome — no download** |

## Install

```bash
git clone git@github.com:zhaidewei/cardshot.git
cd cardshot
cargo build --release
ln -sf "$PWD/target/release/cardshot" ~/.local/bin/cardshot  # ensure ~/.local/bin in PATH
```

Requires Rust 1.75+ and one of: Google Chrome / Chromium / Edge / Brave installed (system Chrome is reused — no extra download).

## Usage

```bash
# Default: every .card → ./cards/card-NN.png at 1080×1440 @2x
cardshot deck.html

# Custom selector + output dir + dimensions
cardshot blog.html -s "section.slide" -o /tmp/out -W 1200 -H 900

# Whole-page screenshot
cardshot foo.html -s body

# 1× scale (non-retina)
cardshot foo.html --scale 1
```

## Options

| Flag                  | Default      | Meaning                                  |
|-----------------------|--------------|------------------------------------------|
| `<INPUT>`             | —            | Local HTML path, `file://` or `http(s)://` URL |
| `-s, --selector`      | `.card`      | CSS selector for elements to screenshot  |
| `-o, --out`           | `./cards`    | Output directory                         |
| `-W, --width`         | `1080`       | Viewport width in CSS pixels             |
| `-H, --height`        | `1440`       | Viewport height in CSS pixels            |
| `--scale`             | `2.0`        | Device pixel ratio (2 = retina)          |
| `--prefix`            | `card`       | Filename prefix → `<prefix>-NN.png`      |
| `--chrome` (`$CARDSHOT_CHROME`) | auto-detect | Override Chrome binary path |
| `--keep-existing`     | false        | Don't delete pre-existing matching PNGs  |

## How it works

1. Launches your system Chrome in headless mode (no separate Chromium download)
2. Loads the HTML at `file://` or `http(s)://`
3. Finds all elements matching the selector
4. For each: gets the bounding box via `DOM.getBoxModel`, then calls CDP `Page.captureScreenshot` with `clip = { ...box, scale: DPR }` and `captureBeyondViewport: true` — no scrolling needed
5. Writes each PNG to `<out>/<prefix>-NN.png`

Single-browser-launch architecture means 8 cards take ~14 s end-to-end (most of that is Chrome boot).

## When to use `cardshot` vs alternatives

- **Use `cardshot`** if you have hand-written HTML+CSS and want pixel-perfect control over each card's design
- **Use `marp-cli`** if you're starting fresh and willing to write Markdown — the authoring experience is much better for slide-style content
- **Use `shot-scraper`** if you need it once and don't want to install Rust toolchain

## Tips

- Add `box-shadow` for visual polish — `cardshot` clips to the element's border box, so shadows extending outside won't bleed into the screenshot
- Use `width: 1080px; height: 1440px` on each card so the viewport matches; otherwise Chrome's responsive layout may surprise you
- For long-form (single tall image) use `-s body` and set `-H` to whatever you need

## License

MIT — see [LICENSE](LICENSE).
