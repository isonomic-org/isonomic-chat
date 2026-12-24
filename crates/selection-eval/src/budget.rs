// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A hard stop for a model that is paid for: a request is made only when
//! the dearest it could be still fits what is left.

use crate::Model;
use harness_log::{ModelEvent, ModelRequest};

/// What a run may cost, in dollars.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub dollars: f64,
    /// Dollars for a million tokens read, and written.
    pub read: f64,
    pub written: f64,
    /// The most tokens one reply may have.
    pub longest: u64,
    /// How many times one request may be sent before it is given up.
    pub tries: u32,
}

/// A model behind a budget.
pub struct Paid<M> {
    model: M,
    budget: Option<Budget>,
    spent: f64,
}

/// Why nothing more is asked.
pub const SPENT: &str = "the budget is spent";

impl<M> Paid<M> {
    pub fn new(model: M, budget: Option<Budget>) -> Self {
        Self {
            model,
            budget,
            spent: 0.0,
        }
    }

    /// The dollars spent, or what they could be where the server did not say.
    pub fn spent(&self) -> f64 {
        self.spent
    }
}

impl Budget {
    fn cost(&self, read: u64, written: u64) -> f64 {
        (read as f64 * self.read + written as f64 * self.written) / 1e6
    }
}

/// More tokens than `request` can be: one for every two bytes of it.
fn most(request: &ModelRequest) -> u64 {
    let body = crate::wire::body(request, "").to_string();
    body.len() as u64 / 2
}

impl<M: Model> Model for Paid<M> {
    fn reply(&mut self, request: &ModelRequest) -> Result<Vec<ModelEvent>, String> {
        let Some(budget) = self.budget else {
            return self.model.reply(request);
        };
        let once = budget.cost(most(request), budget.longest);
        let dearest = once * f64::from(budget.tries);
        if self.spent + dearest > budget.dollars {
            return Err(SPENT.into());
        }
        let reply = self.model.reply(request);
        let usage = reply.iter().flatten().find_map(|e| match e {
            ModelEvent::Done { usage, .. } if usage.input_tokens > 0 => Some(usage),
            _ => None,
        });
        // A request that failed may still be paid for, every time it was sent.
        self.spent += match usage {
            Some(u) => budget.cost(u.input_tokens, u.output_tokens),
            None => dearest,
        };
        reply
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harness_core::Usage;
    use harness_log::ModelStop;

    /// Answers with this usage, or fails, and counts.
    struct Meter(Option<Usage>, usize);

    impl Model for Meter {
        fn reply(&mut self, _: &ModelRequest) -> Result<Vec<ModelEvent>, String> {
            self.1 += 1;
            let stop = ModelStop::End;
            let usage = self.0.ok_or("no answer")?;
            Ok(vec![ModelEvent::Done { stop, usage }])
        }
    }

    fn asked_until_spent(usage: Option<Usage>) -> (usize, f64) {
        let budget = Budget {
            dollars: 1.0,
            read: 2.0,
            written: 10.0,
            longest: 10_000,
            tries: 2,
        };
        let mut paid = Paid::new(Meter(usage, 0), Some(budget));
        let request = serde_json::from_value(serde_json::json!({
            "model": "m", "params": {"max_output_tokens": 1024, "reasoning": "low"},
            "system": "s", "messages": []
        }));
        let request: ModelRequest = request.expect("a request");
        for _ in 0..1_000 {
            if paid.reply(&request).is_err_and(|why| why == SPENT) {
                break;
            }
        }
        (paid.model.1, paid.spent())
    }

    #[test]
    fn it_stops_before_the_budget_is_passed() {
        let usage = Usage {
            input_tokens: 5_000,
            output_tokens: 1_000,
            ..Usage::default()
        };
        let (asked, spent) = asked_until_spent(Some(usage));
        assert!(asked > 10 && spent <= 1.0, "{asked} for {spent}");
    }

    #[test]
    fn a_request_that_failed_counts_as_the_dearest_it_could_be() {
        let (asked, spent) = asked_until_spent(None);
        assert!(
            (1..=5).contains(&asked) && spent <= 1.0,
            "{asked} for {spent}"
        );
    }
}
