# rogueFoot ⚽🎲

A deep, text-based Football (Soccer) Roguelike RPG written in Rust using the Bevy ECS framework.

Create your custom footballer, navigate career opportunities with a tactical World of Darkness (WoD) D10 contested dice pool system, adapt to dynamic precursor scenarios, manage match momentum, level up your skills, and earn promotion to Division 3 without getting your contract terminated.

---

## 🌟 Key Features

- **Dynamic Player Archetypes & Positions**:
  - Play as Striker (**ST**), Winger (**WG**), Midfielder (**MF**), Defender (**DF**), or Goalkeeper (**GK**).
  - Allocate core attributes (*Strength, Agility, Vision, Composure*) and skills (*Shooting, Dribbling, Passing, Tackling, Positioning*) with diminishing returns and meta-bonuses.

- **Contested D10 Dice Resolution Engine**:
  - World of Darkness style resolution: Contested dice pools where rolls $\ge 8$ generate successes.
  - Multi-tiered outcomes: *Critical Success*, *Solid Success*, *Minor Success / Possession*, *Turnover*, *Opponent Goal*, and *Critical Blunder*.

- **Precursor Event Simulation & Tactical Modifiers**:
  - Live tactical lead-ups dynamically modify pool size, Target Number (TN), and critical threshold tiers based on pass quality, weather, momentum, and positioning.

- **Tactical Perception & Hidden Actions**:
  - High `Vision + Positioning` unlocks secret high-reward actions (e.g. *Tactical Vision Overload*, *Positional Mastery Channel Pass*).
  - Multi-phase chained counter-attacks and breakout sequences.

- **Persistent Meta-Progression & Trophy Room**:
  - Track career stats across seasons.
  - Unlock achievements and secret triumphs that grant bonus creation points for future careers.

- **Save / Load System**:
  - Seamlessly save and resume active season runs and meta-achievements.

---

## 🚀 Quick Start

### Prerequisites
- [Rust & Cargo](https://rustup.rs/) (edition 2021+)

### Running Locally
```bash
cargo run
```

### Running Tests
```bash
cargo test
```

---

## 🏗️ Architecture

Built on **Bevy 0.15** (Headless ECS):
- `src/character_creation.rs`: Stat allocation & position drafting.
- `src/match_director.rs`: 90-minute clock simulation & dynamic opportunity generator.
- `src/resolution.rs`: WoD D10 contested dice pool resolution engine.
- `src/outcome_translator.rs`: Translates dice rolls to match events, momentum, and player ratings.
- `src/progression.rs`: Post-match XP gains and training ground leveling.
- `src/achievements.rs` & `src/persistence.rs`: JSON persistence for career and meta-profile achievements.
- `src/season.rs`: League table, 5-match seasons, promotion, and contract security.

---

## 📜 License
MIT
