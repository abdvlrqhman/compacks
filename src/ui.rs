//! Terminal styling in Spacie's palette (near-black, off-white, cyan #07e1fe).
//! Colors only on a real terminal: never when piped (agents read plain text), never with NO_COLOR.
use std::io::IsTerminal;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq)]
enum Depth {
    None,
    Ansi256,
    True,
}

fn depth() -> Depth {
    static D: OnceLock<Depth> = OnceLock::new();
    *D.get_or_init(|| {
        let off = std::env::var_os("NO_COLOR").is_some() || std::env::var("TERM").is_ok_and(|t| t == "dumb") || !std::io::stdout().is_terminal();
        if off && std::env::var_os("FORCE_COLOR").is_none() {
            Depth::None
        } else if std::env::var("COLORTERM").is_ok_and(|c| c.contains("truecolor") || c.contains("24bit")) {
            Depth::True
        } else {
            Depth::Ansi256
        }
    })
}

pub fn color() -> bool {
    depth() != Depth::None
}

fn paint(s: &str, rgb: (u8, u8, u8), c256: u8, bold: bool) -> String {
    let b = if bold { "1;" } else { "" };
    match depth() {
        Depth::None => s.to_string(),
        Depth::True => format!("\x1b[{b}38;2;{};{};{}m{s}\x1b[0m", rgb.0, rgb.1, rgb.2),
        Depth::Ansi256 => format!("\x1b[{b}38;5;{c256}m{s}\x1b[0m"),
    }
}

pub fn cyan(s: &str) -> String {
    paint(s, (7, 225, 254), 45, false)
}
pub fn accent(s: &str) -> String {
    paint(s, (7, 225, 254), 45, true)
}
pub fn text(s: &str) -> String {
    paint(s, (242, 240, 235), 255, false)
}
pub fn bold(s: &str) -> String {
    paint(s, (242, 240, 235), 255, true)
}
pub fn muted(s: &str) -> String {
    paint(s, (139, 152, 165), 246, false)
}
pub fn dim(s: &str) -> String {
    paint(s, (74, 88, 102), 240, false)
}
pub fn red(s: &str) -> String {
    paint(s, (255, 93, 115), 204, false)
}

/// The mark: a "C" of characters going loose → dense, pouring into a solid cyan core.
const MARK: [&str; 11] = [
    "      ====--------",
    "  ========----------",
    "======          ----::",
    "====",
    "++++  @@@@@@",
    "++++  @@@@@@  ##++--::",
    "++++  @@@@@@",
    "++++",
    "++++++          ######",
    "  ++**********######",
    "      ********####",
];

fn mark_line(l: &str) -> String {
    l.chars()
        .map(|c| match c {
            '@' => cyan("█"),
            ':' | '-' => dim(&c.to_string()),
            '=' | '+' => muted(&c.to_string()),
            ' ' => " ".into(),
            _ => text(&c.to_string()),
        })
        .collect()
}

pub fn banner() -> String {
    let side = [
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        format!("{}  {}", bold("compacks"), dim(env!("CARGO_PKG_VERSION"))),
        muted("compaction that keeps what matters"),
        format!("{} {}", dim("by"), text("Spacie · spacie.net")),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ];
    MARK.iter().zip(side).map(|(m, s)| format!("  {}{}    {s}", mark_line(m), " ".repeat(22 - m.chars().count()))).collect::<Vec<_>>().join("\n")
}

/// `▕██████░░░░▏` filled to `frac`.
pub fn bar(frac: f64, width: usize) -> String {
    let full = ((frac.clamp(0.0, 1.0)) * width as f64).round() as usize;
    let fill = "█".repeat(full);
    let rest = "░".repeat(width - full);
    let fill = if frac >= 0.9 {
        cyan(&fill)
    } else if frac >= 0.5 {
        text(&fill)
    } else {
        red(&fill)
    };
    format!("{}{fill}{}{}", dim("▕"), dim(&rest), dim("▏"))
}

/// Terminal width: $COLUMNS, else 100.
pub fn width() -> usize {
    std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()).filter(|w: &usize| *w >= 40).unwrap_or(100)
}

/// Cut `s` to `w` visible characters with an ellipsis.
pub fn fit(s: &str, w: usize) -> String {
    if s.chars().count() <= w { s.to_string() } else { format!("{}…", s.chars().take(w.saturating_sub(1)).collect::<String>().trim_end()) }
}

/// Make a rendered pack pleasant on a terminal; plain text stays untouched when piped.
pub fn pack(md: &str) -> String {
    if !color() {
        return md.to_string();
    }
    let w = width().saturating_sub(4);
    let attr = |l: &str, k: &str| l.split(&format!("{k}=\"")).nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
    md.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with("Your context was") && !l.starts_with("</compact-pack"))
        .map(|l| if l.starts_with("<compact-pack") { l.to_string() } else { fit(&l.replace("_(", "(").replace(")_", ")"), w) })
        .map(|l| {
            let l = l.as_str();
            if let Some(h) = l.strip_prefix("## ") {
                format!("\n{} {}", cyan("▌"), accent(h))
            } else if l.starts_with("<compact-pack") {
                format!(
                    "{}  {}",
                    bold("compact pack"),
                    muted(&format!(
                        "{} · {} events · {} {} · {}",
                        attr(l, "harness"),
                        attr(l, "events"),
                        attr(l, "compactions"),
                        if attr(l, "compactions") == "1" { "compaction" } else { "compactions" },
                        attr(l, "session").chars().take(8).collect::<String>()
                    ))
                )
            } else if let Some(q) = l.strip_prefix("> ") {
                format!("{} {}", dim("│"), refs(q, text))
            } else if let Some(item) = l.strip_prefix("- ") {
                let (main, detail) = item.split_once(" — ").map(|(a, b)| (a, Some(b))).unwrap_or((item, None));
                let main = if let Some(m) = main.strip_prefix("✓ ") { format!("{} {}", cyan("✓"), muted(m)) } else { refs(main, text) };
                format!("{} {main}{}", dim("·"), detail.map(|d| format!(" {} {}", dim("—"), refs(d, muted))).unwrap_or_default())
            } else if l.starts_with('_') {
                muted(l.trim_matches('_'))
            } else {
                muted(l)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// Dim the `‹n›` references inside a line, style the rest with `f`.
fn refs(s: &str, f: fn(&str) -> String) -> String {
    match s.rfind(" ‹") {
        Some(i) if s.ends_with('›') => format!("{}{}", f(&s[..i]), dim(&s[i..])),
        _ => f(s),
    }
}
