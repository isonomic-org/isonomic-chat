// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the app and the engine's processes take of the machine, in megabytes.

use std::collections::BTreeMap;
use std::process::Command;

#[derive(Clone, Debug, Default)]
pub struct Usage {
    /// What the system counts as the app's own, compressed memory included.
    /// None where the system does not say.
    pub footprint: Option<f64>,
    /// The app's memory that is resident now.
    pub resident: f64,
    /// The engine's processes by name, resident now.
    pub engine: BTreeMap<String, f64>,
}

impl Usage {
    /// Of the app that is process `app`.
    pub fn of(app: u32) -> Self {
        let mut usage = Self {
            footprint: footprint(app),
            ..Self::default()
        };
        let listed = said("ps", &["-axo", "pid=,rss=,comm="]);
        for line in listed.lines() {
            let mut parts = line.split_whitespace();
            let (Some(id), Some(size)) = (parts.next(), parts.next()) else {
                continue;
            };
            let size = size.parse::<f64>().unwrap_or_default() / 1024.;
            let command = parts.collect::<Vec<_>>().join(" ");
            let name = command.rsplit('/').next().unwrap_or_default();
            if id == app.to_string() {
                usage.resident = size;
            } else if ["isonomic", "llama", "postgres", "valkey", "qdrant"]
                .iter()
                .any(|part| name.contains(part))
            {
                *usage.engine.entry(name.to_owned()).or_default() += size;
            }
        }
        usage
    }

    /// The number a run holds to its limit.
    pub fn app(&self) -> f64 {
        self.footprint.unwrap_or(self.resident)
    }
}

impl std::fmt::Display for Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.footprint {
            Some(size) => write!(f, "app {size:.0} MB ({:.0} resident)", self.resident)?,
            None => write!(f, "app {:.0} MB resident", self.resident)?,
        }
        for (name, size) in &self.engine {
            write!(f, ", {name} {size:.0}")?;
        }
        Ok(())
    }
}

/// "Physical footprint:   123.4M" in the system's own summary of a process.
fn footprint(id: u32) -> Option<f64> {
    let summary = said("vmmap", &["--summary", &id.to_string()]);
    let line = summary
        .lines()
        .find_map(|line| line.strip_prefix("Physical footprint:"))?;
    let size = line.trim();
    let number = size.trim_end_matches(char::is_alphabetic).parse::<f64>();
    let unit = match size.chars().last()? {
        'K' => 1. / 1024.,
        'M' => 1.,
        'G' => 1024.,
        _ => return None,
    };
    number.ok().map(|number| number * unit)
}

fn said(program: &str, args: &[&str]) -> String {
    let asked = Command::new(program).args(args).output();
    asked
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

/// The middle one, so that a single odd reading decides nothing.
pub fn middle(numbers: &[f64]) -> f64 {
    let mut sorted = numbers.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len() / 2).copied().unwrap_or_default()
}
