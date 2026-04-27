use anyhow::{anyhow, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use clap::Parser;
use headless_chrome::protocol::cdp::Page::{
    CaptureScreenshot, CaptureScreenshotFormatOption, Viewport,
};
use headless_chrome::{Browser, LaunchOptions};
use std::path::{Path, PathBuf};

/// Screenshot every HTML element matching a CSS selector to its own PNG.
///
/// Defaults are tuned for 小红书 carousel cards (1080×1440 @2x).
#[derive(Parser)]
#[command(name = "cardshot", version, about, long_about = None)]
struct Cli {
    /// Input HTML file (local path or URL)
    input: String,

    /// CSS selector for elements to screenshot
    #[arg(short, long, default_value = ".card")]
    selector: String,

    /// Output directory
    #[arg(short, long, default_value = "./cards")]
    out: PathBuf,

    /// Viewport width in CSS pixels
    #[arg(short = 'W', long, default_value_t = 1080)]
    width: u32,

    /// Viewport height in CSS pixels
    #[arg(short = 'H', long, default_value_t = 1440)]
    height: u32,

    /// Device scale factor (2.0 = retina)
    #[arg(long, default_value_t = 2.0)]
    scale: f64,

    /// Output filename prefix → <prefix>-NN.png
    #[arg(long, default_value = "card")]
    prefix: String,

    /// Override Chrome/Chromium binary path
    #[arg(long, env = "CARDSHOT_CHROME")]
    chrome: Option<PathBuf>,

    /// Don't delete pre-existing <prefix>-*.png in out dir
    #[arg(long)]
    keep_existing: bool,
}

fn find_chrome() -> Option<PathBuf> {
    let mac = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
    ];
    for p in mac {
        if Path::new(p).exists() {
            return Some(PathBuf::from(p));
        }
    }
    for n in &["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "chrome"] {
        if let Ok(p) = which::which(n) {
            return Some(p);
        }
    }
    None
}

fn resolve_url(input: &str) -> Result<String> {
    if input.starts_with("http://") || input.starts_with("https://") || input.starts_with("file://") {
        return Ok(input.to_string());
    }
    let p = Path::new(input);
    if !p.exists() {
        return Err(anyhow!("input not found: {input}"));
    }
    let abs = p.canonicalize()?;
    Ok(format!("file://{}", abs.display()))
}

fn clean_existing(out: &Path, prefix: &str) -> Result<usize> {
    let mut n = 0;
    for entry in std::fs::read_dir(out)? {
        let entry = entry?;
        let name = entry.file_name();
        let s = name.to_string_lossy();
        if s.starts_with(&format!("{prefix}-")) && s.ends_with(".png") {
            std::fs::remove_file(entry.path())?;
            n += 1;
        }
    }
    Ok(n)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let url = resolve_url(&cli.input)?;
    let chrome = cli
        .chrome
        .clone()
        .or_else(find_chrome)
        .ok_or_else(|| anyhow!("Chrome/Chromium not found. Install one or pass --chrome <PATH>"))?;

    let opts = LaunchOptions::default_builder()
        .path(Some(chrome))
        .window_size(Some((cli.width, cli.height)))
        .build()
        .map_err(|e| anyhow!("launch options: {e}"))?;
    let browser = Browser::new(opts).context("failed to launch Chrome")?;
    let tab = browser.new_tab().context("failed to open new tab")?;

    tab.navigate_to(&url)?.wait_until_navigated()?;

    let elements = tab
        .find_elements(&cli.selector)
        .with_context(|| format!("no elements match selector '{}'", cli.selector))?;
    if elements.is_empty() {
        return Err(anyhow!("no elements match selector '{}'", cli.selector));
    }

    std::fs::create_dir_all(&cli.out)?;
    if !cli.keep_existing {
        let removed = clean_existing(&cli.out, &cli.prefix)?;
        if removed > 0 {
            println!("→ cleaned {removed} stale png(s)");
        }
    }

    println!(
        "→ {} elements matching '{}', rendering at {}×{}@{}x",
        elements.len(),
        cli.selector,
        cli.width,
        cli.height,
        cli.scale
    );

    for (i, el) in elements.iter().enumerate() {
        let path = cli.out.join(format!("{}-{:02}.png", cli.prefix, i + 1));
        let bm = el
            .get_box_model()
            .with_context(|| format!("get_box_model of element #{} failed", i + 1))?;
        // Use border quad (outer edge of element, before shadow). top_left → bottom_right.
        let clip = Viewport {
            x: bm.border.top_left.x,
            y: bm.border.top_left.y,
            width: bm.width as f64,
            height: bm.height as f64,
            scale: cli.scale,
        };
        let resp = tab
            .call_method(CaptureScreenshot {
                format: Some(CaptureScreenshotFormatOption::Png),
                quality: None,
                clip: Some(clip),
                from_surface: Some(true),
                capture_beyond_viewport: Some(true),
                optimize_for_speed: Some(false),
            })
            .with_context(|| format!("screenshot of element #{} failed", i + 1))?;
        let png = B64.decode(resp.data).context("base64 decode failed")?;
        std::fs::write(&path, &png)?;
        println!(
            "  {}  ({} KB)",
            path.file_name().unwrap().to_string_lossy(),
            png.len() / 1024
        );
    }

    println!("\n✓ saved to {}", cli.out.canonicalize()?.display());
    Ok(())
}
