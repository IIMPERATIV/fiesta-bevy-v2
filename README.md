# Fiesta in Rust

<p align="center">
  <img src="assets/header.png" width="560" alt="Fiesta in Rust">
</p>

<p align="center">
  <a href="https://github.com/IIMPERATIV/fiesta-bevy-v2/actions/workflows/verify.yml">
    <img alt="verify" src="https://github.com/IIMPERATIV/fiesta-bevy-v2/actions/workflows/verify.yml/badge.svg?branch=main">
  </a>
  <img alt="roadmap" src="https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/IIMPERATIV/fiesta-bevy-v2/badges/roadmap.json">
  <img alt="corpus" src="https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/IIMPERATIV/fiesta-bevy-v2/badges/corpus.json">
  <img alt="NIF runtime" src="https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/IIMPERATIV/fiesta-bevy-v2/badges/nif.json">
  <img alt="license" src="https://img.shields.io/github/license/IIMPERATIV/fiesta-bevy-v2">
</p>

<p align="center">
  <sub>
    <strong>roadmap:</strong> closed task files &bull; 
    <strong>corpus:</strong> parsed files &bull; 
    <strong>NIF runtime:</strong> block types with a full or partial apply stage
  </sub>
</p>

---

## Overview

**Fiesta in Rust** is a clean-room, single-player offline reimplementation of *Fiesta Online*, built with Rust and the [Bevy](https://bevyengine.org/) game engine. 

This project aims to recreate the complete MMORPG experience as a standalone offline RPG. It faithfully replicates original client behavior while simulating server-side mechanics locally.

> **Legal Notice:** This repository contains engine and tool code only. All original game assets remain the intellectual property of their respective owners and are never distributed or committed here. You must supply your own legal installation of *Fiesta Online* to run the client.

## Current Status & Roadmap

The project is currently in active foundational development.

All architectural decisions, corpus benchmarks, and code from the initial prototype are preserved in the git history under the `reference/v1` tag.

Why v2? Because i borked up the first Version :P

## Architectural Principles

Development is governed by strict engineering standards to ensure accuracy and maintainability:

- **Full-Game Scope:** Every vertical slice is a direct step toward a complete, playable offline RPG—not an isolated tech demo.
- **Strict Fidelity:** Mechanics stay true to the original game. Gameplay is never invented; where authored data links are absent, fallbacks are explicitly marked and documented.
- **Data-Driven Design:** Relies strictly on authored data links. Magic numbers, calibrated constants, and undocumented per-asset overrides are prohibited.
- **Zero Silent Failures:** Every file and NIF block is accounted for. Unknown bytes, blocks, and fields result in typed errors or explicit documentation rather than being silently ignored.
- **Pure Parsers:** Format parsers operate strictly as pure functions (`&[u8]` in, typed value or error out) with zero dependencies on Bevy or filesystem I/O.
- **Automated Verification:** A single quality gate (`tools/verify`) validates every milestone by running builds, unit tests, corpus sweeps, and map integrity checks.

## License

This project is dual-licensed under either of:

- **MIT License** ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)
- **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)