//! The window stays quick with a large LV. What can be counted is counted, which gives the same
//! result on every machine. The one time limit is far above what is usual, so that a slow
//! runner passes and only a real mistake fails.
//!
//! Real times: `cargo test --release -p openava-gui --test speed -- --nocapture`
#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use common::*;

/// Only the rows on screen are drawn, however long the LV is.
#[test]
fn a_frame_costs_the_same_for_every_length() {
    let mut large = window(huge());
    let begun = Instant::now();
    large.run_steps(20);
    println!("a frame with 3,000 positions: {:?}", begun.elapsed() / 20);
    let painted = large.output().shapes.len();
    assert!(painted < 3_000, "{painted} shapes for one frame");
}

#[test]
fn an_idle_window_rests() {
    let mut w = window(huge());
    w.run_steps(5);
    let pause = w.output().viewport_output.values().map(|v| v.repaint_delay).min().unwrap();
    assert!(pause >= Duration::from_millis(500), "draws again after {pause:?} without a reason");
}

#[test]
fn an_edit_in_a_large_lv_is_quick() {
    let mut w = window(huge());
    let begun = Instant::now();
    enter(&mut w, "EP € 01.0010", "97");
    let took = begun.elapsed();
    println!("typing and storing a price among 3,000 positions: {took:?}");
    assert!(took < Duration::from_secs(5), "{took:?}");
    assert_eq!(tree(&w).items()[0].item.unit_price, Some(price("97")));
}
