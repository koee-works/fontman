//! Output for people.

use crate::library::{Changes, Details, Found, Group, MatchReport, State, Style, Unresolved};
use std::fmt::Write;

/// Names come out of font files, which anyone can make: leave out anything
/// that could steer the terminal.
pub fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

fn count(n: usize, one: &str) -> String {
    match (n, one.strip_suffix('y')) {
        (1, _) => format!("1 {one}"),
        (n, Some(stem)) => format!("{n} {stem}ies"),
        (n, None) => format!("{n} {one}s"),
    }
}

fn state(s: State) -> &'static str {
    match s {
        State::On => "on",
        State::Off => "off",
        State::System => "installed",
    }
}

fn full(s: &Style) -> String {
    clean(&format!("{} {}", s.family, s.style))
}

fn path(out: &mut String, s: &Style) {
    if let Some(p) = &s.path {
        let _ = writeln!(out, "      {}", clean(&p.to_string_lossy()));
    }
}

pub fn found(f: &Found) -> String {
    let mut out = String::new();
    if f.total == 0 {
        return "No fonts match.\n".into();
    }
    let width = f.families.iter().map(|f| f.name.chars().count()).max().unwrap_or(0).min(40);
    for fam in &f.families {
        let on = fam.styles.iter().filter(|s| s.state != State::Off).count();
        let status = match (on, fam.styles.len()) {
            _ if fam.styles.iter().all(|s| s.state == State::System) => "installed".into(),
            (0, _) => "off".into(),
            (on, all) if on == all => "on".into(),
            (on, _) => format!("{on} on"),
        };
        let _ = write!(
            out,
            "{:width$}  {:>10}  {status:<9}  {}",
            clean(&fam.name),
            count(fam.styles.len(), "style"),
            fam.category.as_deref().unwrap_or("")
        );
        out.truncate(out.trim_end().len());
        out.push('\n');
        for s in &fam.styles {
            path(&mut out, s);
        }
    }
    if f.total > f.families.len() {
        let _ = writeln!(out, "{} more. Use --limit to see them.", count(f.total - f.families.len(), "family"));
    }
    out
}

pub fn details(all: &[Details]) -> String {
    let mut out = String::new();
    for d in all {
        let _ = writeln!(out, "{}", clean(&d.family.name));
        let axes: Vec<String> = d.axes.iter().map(|a| format!("{} {}–{}", a.tag, a.min, a.max)).collect();
        for (label, value) in [
            ("Category", d.family.category.clone().unwrap_or_default()),
            ("Tags", d.family.tags.join(", ")),
            ("Collections", d.collections.join(", ")),
            ("Axes", axes.join(", ")),
            ("Scripts", d.scripts.join(", ")),
            ("Features", d.features.join(" ")),
        ] {
            if !value.is_empty() {
                let _ = writeln!(out, "  {label}: {}", clean(&value));
            }
        }
        let _ = writeln!(out, "  Styles:");
        for s in &d.family.styles {
            let _ = writeln!(
                out,
                "    {:<9}  {:>4}  {}{}",
                state(s.state),
                s.weight,
                clean(&s.style),
                s.postscript_name.as_ref().map(|p| format!("  ({})", clean(p))).unwrap_or_default()
            );
            path(&mut out, s);
        }
    }
    out
}

fn unresolved(out: &mut String, choose: &[Unresolved], missing: &[Unresolved]) {
    for u in choose {
        let _ = writeln!(out, "{}: several files have this name. Use an id to choose:", clean(&u.name));
        for s in &u.options {
            let _ = writeln!(out, "  {}  {}", &s.id[..12.min(s.id.len())], full(s));
            path(out, s);
        }
    }
    for u in missing {
        let _ = write!(out, "Not in your library: {}", clean(&u.name));
        if !u.options.is_empty() {
            let near: Vec<String> = u.options.iter().map(full).collect();
            let _ = write!(out, " (close: {})", near.join(", "));
        }
        out.push('\n');
    }
}

pub fn report(r: &MatchReport) -> String {
    let mut out = String::new();
    for (label, list) in [("On", &r.on), ("Off", &r.off)] {
        for m in list {
            let what = match m.styles.as_slice() {
                [one] => full(one),
                many => count(many.len(), "style"),
            };
            let _ = writeln!(out, "{label}: {} ({what})", clean(&m.name));
        }
    }
    unresolved(&mut out, &r.choose, &r.missing);
    if out.is_empty() {
        out.push_str("No names to check.\n");
    }
    out
}

pub fn changes(c: &Changes, on: bool) -> String {
    let mut out = String::new();
    let word = if on { "on" } else { "off" };
    if !c.changed.is_empty() {
        let verb = if c.dry_run { "Would switch" } else { "Switched" };
        let _ = writeln!(out, "{verb} {word} {}:", count(c.changed.len(), "style"));
        for s in &c.changed {
            let _ = writeln!(out, "  {}", full(s));
            path(&mut out, s);
        }
        if on && !c.dry_run {
            out.push_str("Apps already open may need a restart to see them.\n");
        }
    }
    if !c.unchanged.is_empty() {
        let _ = writeln!(out, "Already {word}: {}.", count(c.unchanged.len(), "style"));
    }
    for f in &c.failed {
        let _ = writeln!(out, "Couldn't switch {word} {}: {}", full(&f.style), clean(&f.error));
    }
    unresolved(&mut out, &c.choose, &c.missing);
    if out.is_empty() {
        out.push_str("Nothing to switch.\n");
    }
    out
}

pub fn groups(g: &[Group], unit: &str, what: &str) -> String {
    if g.is_empty() {
        return format!("You have no {what} yet.\n");
    }
    g.iter().map(|g| format!("{}  ({})\n", clean(&g.name), count(g.count, unit))).collect()
}
