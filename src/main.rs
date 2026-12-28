#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod converter;
mod donut;
mod updater;

use std::env;
use std::path::PathBuf;
use converter::{convert_file, TargetFormat};

fn main() {
    let args: Vec<String> = env::args().collect();

    // CLI mode: vortex convert <file> --to <format>
    if args.len() >= 2 && args[1] == "convert" {
        if args.len() < 5 || args[3] != "--to" {
            eprintln!("Usage: vortex convert <file_path> --to <pdf|docx|xlsx|pptx|txt|md|json|csv|png|jpg|webp|ico|html|mp4|mkv|webm|gif|mp3|wav|m4a|flac|ogg>");
            std::process::exit(1);
        }
        let input = PathBuf::from(&args[2]);
        let Some(target) = TargetFormat::from_str(&args[4]) else {
            eprintln!("Format tujuan tidak dikenal: {}", args[4]);
            std::process::exit(1);
        };
        match convert_file(&input, target) {
            Ok(out) => {
                println!("OK: {}", out.display());
            }
            Err(e) => {
                eprintln!("ERROR: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    // Default: run System Tray + Ctrl-Drag Donut Menu
    donut::run_tray_and_donut();
}
