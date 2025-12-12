use std::{
    io::{self, Write},
    thread,
    time::Duration,
};

use anyhow::{Context, Result, bail};
use clap::Parser;
use terminal_size::{Height, Width, terminal_size};

const FRAME_DELAY_MS: u64 = 75;
const COLOR_PREFIX: &str = "\x1b[38;5;213m";
const COLOR_RESET: &str = "\x1b[0m";
const CLEAR_SEQUENCE: &str = "\x1b[2J\x1b[3J\x1b[H";
const HORIZONTAL_BIAS: usize = 4;
const FRAMES_JSON: &str = include_str!("../animation-frames.json");

#[derive(Parser, Debug)]
#[command(
    name = "ghostty-splash",
    about = "Play the Ghostty splash animation from animation-frames.json",
    version
)]
struct Cli {
    /// Loop forever instead of stopping after a fixed number of runs
    #[arg(short = 'l', long = "loop")]
    loop_forever: bool,

    /// Number of times the animation should run (ignored when --loop is set)
    #[arg(short = 'n', long = "count", value_name = "COUNT", default_value_t = 1)]
    count: u32,

    /// Disable color output
    #[arg(long = "no-color")]
    no_color: bool,

    /// Speed multiplier; values > 1 speed up playback, < 1 slow it down
    #[arg(short = 's', long = "speed", default_value_t = 1.0)]
    speed: f32,

    /// Maximum number of frames to show before stopping (across loops)
    #[arg(long = "max-frames")]
    max_frames: Option<u32>,
}

type Frame = Vec<String>;

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.count == 0 && !cli.loop_forever {
        bail!("--count must be at least 1 when --loop is not set");
    }
    if cli.speed <= 0.0 {
        bail!("--speed must be greater than 0");
    }
    if let Some(limit) = cli.max_frames {
        if limit == 0 {
            bail!("--max-frames must be greater than 0 when provided");
        }
    }

    let frames = load_frames()?;
    if frames.is_empty() {
        bail!("No frames embedded in the binary");
    }

    play_animation(&frames, &cli)?;
    Ok(())
}

fn load_frames() -> Result<Vec<Frame>> {
    let frames: Vec<Frame> =
        serde_json::from_str(FRAMES_JSON).context("Failed to parse embedded animation")?;
    Ok(frames)
}

fn play_animation(frames: &[Frame], cli: &Cli) -> Result<()> {
    let _cursor_guard = CursorGuard::new();
    let mut stdout = io::stdout();

    let delay = frame_delay(cli.speed);
    let color_enabled = !cli.no_color;

    let mut total_shown = 0usize;
    let frame_limit = cli.max_frames.map(|n| n as usize);

    if cli.loop_forever {
        loop {
            if reached_limit(frame_limit, total_shown) {
                break;
            }
            let to_show = remaining_limit(frame_limit, total_shown);
            let shown = display_frames(frames, color_enabled, delay, to_show, &mut stdout)?;
            if shown == 0 {
                break;
            }
            total_shown += shown;
        }
    } else {
        for _ in 0..cli.count {
            if reached_limit(frame_limit, total_shown) {
                break;
            }
            let to_show = remaining_limit(frame_limit, total_shown);
            let shown = display_frames(frames, color_enabled, delay, to_show, &mut stdout)?;
            total_shown += shown;
        }
    }

    clear_screen(&mut stdout)?;
    Ok(())
}

fn display_frames(
    frames: &[Frame],
    color_enabled: bool,
    delay: Duration,
    remaining: Option<usize>,
    stdout: &mut io::Stdout,
) -> Result<usize> {
    let mut shown = 0usize;
    for frame in frames {
        if let Some(limit) = remaining {
            if shown >= limit {
                break;
            }
        }
        render_frame(frame, color_enabled, stdout)?;
        thread::sleep(delay);
        shown += 1;
    }
    Ok(shown)
}

fn render_frame(frame: &[String], color_enabled: bool, stdout: &mut io::Stdout) -> Result<()> {
    let (term_width, term_height) = terminal_dimensions();
    let (frame_width, frame_height) = frame_dimensions(frame);
    let vertical_padding = term_height.saturating_sub(frame_height) / 2;
    let horizontal_padding = term_width.saturating_sub(frame_width) / 2 + HORIZONTAL_BIAS;
    let horizontal_pad = " ".repeat(horizontal_padding);

    write!(stdout, "{CLEAR_SEQUENCE}")?;
    for _ in 0..vertical_padding {
        writeln!(stdout)?;
    }

    for line in frame {
        let formatted = format_line(line, color_enabled);
        writeln!(stdout, "{horizontal_pad}{formatted}")?;
    }

    stdout.flush()?;
    Ok(())
}

fn format_line(line: &str, color_enabled: bool) -> String {
    if !color_enabled {
        return line.replace("<c>", "").replace("</c>", "");
    }

    let mut rendered = String::with_capacity(line.len());
    let mut remainder = line;
    while let Some(start) = remainder.find("<c>") {
        rendered.push_str(&remainder[..start]);
        remainder = &remainder[start + 3..];
        if let Some(end) = remainder.find("</c>") {
            let colored = &remainder[..end];
            rendered.push_str(COLOR_PREFIX);
            rendered.push_str(colored);
            rendered.push_str(COLOR_RESET);
            remainder = &remainder[end + 4..];
        } else {
            rendered.push_str("<c>");
            rendered.push_str(remainder);
            return rendered;
        }
    }

    rendered.push_str(remainder);
    rendered
}

fn frame_delay(speed: f32) -> Duration {
    let scaled_ms = (FRAME_DELAY_MS as f32 / speed).max(1.0);
    Duration::from_micros((scaled_ms * 1000.0) as u64)
}

fn reached_limit(limit: Option<usize>, shown: usize) -> bool {
    if let Some(limit) = limit {
        shown >= limit
    } else {
        false
    }
}

fn remaining_limit(limit: Option<usize>, shown: usize) -> Option<usize> {
    limit.map(|limit| limit.saturating_sub(shown))
}

fn frame_dimensions(frame: &[String]) -> (usize, usize) {
    let height = frame.len();
    let width = frame
        .iter()
        .map(|line| visible_width(line))
        .max()
        .unwrap_or(0);
    (width, height)
}

fn visible_width(line: &str) -> usize {
    line.replace("<c>", "").replace("</c>", "").chars().count()
}

fn terminal_dimensions() -> (usize, usize) {
    if let Some((Width(w), Height(h))) = terminal_size() {
        (w as usize, h as usize)
    } else {
        (80, 24)
    }
}

fn clear_screen(stdout: &mut io::Stdout) -> Result<()> {
    write!(stdout, "{CLEAR_SEQUENCE}")?;
    stdout.flush()?;
    Ok(())
}

struct CursorGuard;

impl CursorGuard {
    fn new() -> Self {
        print!("\x1b[?25l");
        let _ = io::stdout().flush();
        Self
    }
}

impl Drop for CursorGuard {
    fn drop(&mut self) {
        print!("\x1b[?25h");
        let _ = io::stdout().flush();
    }
}
