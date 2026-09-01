//! `bolt` — гроза в терминале: цикл кадров, терминал, аргументы.

mod buffer;
mod color;
mod lightning;
mod sim;

use std::io::{self, stdout};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::terminal::{
    Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
    enable_raw_mode, size,
};
use crossterm::{cursor, execute, queue};

use buffer::FrameBuffer;
use color::Palette;
use sim::Storm;

fn main() {
    if let Err(err) = run() {
        let _ = restore_terminal();
        eprintln!("bolt: {err}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let pal = parse_args().map_err(io::Error::other)?;
    let mut stdout = stdout();
    enable_raw_mode()?;
    execute!(
        stdout,
        EnterAlternateScreen,
        cursor::Hide,
        Clear(ClearType::All)
    )?;
    let _guard = TerminalGuard;

    let (cols, rows) = term_size()?;
    let mut buf = FrameBuffer::new(cols, rows);
    let mut storm = Storm::new();
    let mut prev = Instant::now();

    'frames: loop {
        while event::poll(Duration::from_millis(0))? {
            match event::read()? {
                Event::Key(key) if is_quit(&key) => break 'frames,
                Event::Resize(cols, rows) => {
                    buf.resize(cols.max(1), rows.max(1));
                    storm.resize();
                    queue!(stdout, Clear(ClearType::All))?;
                }
                _ => {}
            }
        }

        let now = Instant::now();
        let dt = (now - prev).as_secs_f32().min(0.05);
        prev = now;

        let (cols, rows) = term_size()?;
        if cols != buf.cols() || rows != buf.rows() {
            buf.resize(cols, rows);
            storm.resize();
        }

        storm.tick(dt, &mut buf);
        buf.flush(pal, &mut stdout)?;

        let frame = Duration::from_millis(16);
        let spent = now.elapsed();
        if spent < frame {
            std::thread::sleep(frame - spent);
        }
    }

    Ok(())
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = restore_terminal();
    }
}

fn restore_terminal() -> io::Result<()> {
    let mut out = stdout();
    execute!(
        out,
        cursor::Show,
        LeaveAlternateScreen,
        crossterm::style::ResetColor
    )?;
    disable_raw_mode()?;
    Ok(())
}

fn is_quit(key: &KeyEvent) -> bool {
    matches!(
        key,
        KeyEvent {
            code: KeyCode::Esc,
            ..
        } | KeyEvent {
            code: KeyCode::Char('q'),
            ..
        } | KeyEvent {
            code: KeyCode::Char('c'),
            modifiers: KeyModifiers::CONTROL,
            ..
        }
    )
}

fn term_size() -> io::Result<(u16, u16)> {
    let (cols, rows) = size()?;
    Ok((cols.max(1), rows.max(1)))
}

fn parse_args() -> Result<Palette, String> {
    let mut color = "blue".to_string();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            "-c" | "--color" => {
                color = args
                    .next()
                    .ok_or_else(|| "missing value for --color".to_string())?;
            }
            other if other.starts_with("--color=") => {
                color = other.trim_start_matches("--color=").to_string();
            }
            other => {
                return Err(format!("unknown argument '{other}'. try bolt --help"));
            }
        }
    }
    Palette::from_name(&color)
}

fn print_help() {
    println!(
        "\
bolt — thunderstorm in the terminal

USAGE:
    bolt [OPTIONS]

OPTIONS:
    -c, --color <COLOR>  blue, gold, violet, green, red, cyan, orange, ice  [default: blue]
    -h, --help           Print help

KEYS:
    q, Esc               Quit"
    );
}
