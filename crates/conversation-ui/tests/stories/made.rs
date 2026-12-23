// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inputs made from a component's own schema, the same ones on each run:
//! some it takes, some with one thing wrong.

use serde_json::{Map, Value, json};

/// A small generator of numbers that repeats itself for the same seed.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(2_654_435_769).wrapping_add(1))
    }

    /// A number below `n`.
    pub fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }

    /// `items` in another order.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for at in (1..items.len()).rev() {
            items.swap(at, self.roll(at + 1));
        }
    }
}

const LETTERS: [char; 10] = ['a', 'B', '7', ' ', 'é', '✓', '"', '\\', '|', '*'];

/// A value the schema allows on its own; a rule across fields may still
/// refuse it.
pub fn made(schema: &Value, dice: &mut Dice) -> Value {
    if let Some(options) = schema["enum"].as_array() {
        return options[dice.roll(options.len())].clone();
    }
    let bound = |key: &str, or: u64| schema[key].as_u64().unwrap_or(or) as usize;
    match schema["type"].as_str() {
        Some("string") => {
            let (least, most) = (bound("minLength", 0), bound("maxLength", 40).min(60));
            let length = least + dice.roll(most - least + 1);
            // The first is never a space, so a title is never blank.
            let letter = |n| LETTERS[if n == 0 { 0 } else { dice.roll(LETTERS.len()) }];
            Value::String((0..length).map(letter).collect())
        }
        Some("integer") => {
            let least = schema["minimum"].as_i64().unwrap_or(0);
            let most = schema["maximum"].as_i64().unwrap_or(least + 100);
            json!(least + dice.roll((most - least + 1) as usize) as i64)
        }
        Some("number") => json!(dice.roll(2_000) as f64 / 8. - 50.),
        Some("boolean") => json!(dice.roll(2) == 0),
        Some("array") => {
            let (least, most) = (bound("minItems", 0), bound("maxItems", 4));
            let length = least + dice.roll(most.min(least + 4) - least + 1);
            (0..length).map(|_| made(&schema["items"], dice)).collect()
        }
        _ => {
            let required = schema["required"].as_array().cloned().unwrap_or_default();
            let fields = schema["properties"].as_object().cloned();
            let mut value = Map::new();
            for (name, field) in fields.unwrap_or_default() {
                if required.contains(&json!(name)) || dice.roll(2) == 0 {
                    value.insert(name, made(&field, dice));
                }
            }
            Value::Object(value)
        }
    }
}

/// `input` with one thing the schema never allows, and the field it is in.
pub fn spoiled(schema: &Value, mut input: Value, dice: &mut Dice) -> (Value, String) {
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    let field = required[dice.roll(required.len())]
        .as_str()
        .expect("a name");
    let fields = input.as_object_mut().expect("an object");
    let field = match dice.roll(3) {
        0 => {
            fields.remove(field);
            field
        }
        1 => {
            fields.insert(field.to_owned(), json!({"not": "this"}));
            field
        }
        _ => {
            fields.insert("extra_field".to_owned(), json!(1));
            "extra_field"
        }
    };
    (input, field.to_owned())
}
