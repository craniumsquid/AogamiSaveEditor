//! Aogami: a save editor for Shin Megami Tensei V: Vengeance on PC.
//!
//! A save is read in layers: [`container`] (encryption and hash), [`gvas`] (the Unreal
//! Engine header), then [`game`] by the offsets in [`layout`]. [`slots`] finds the saves and
//! [`write`] puts an edited save back over its slot.

pub mod container;
pub mod diff;
pub mod game;
pub mod gamedata;
pub mod gvas;
pub mod layout;
pub mod sample;
pub mod session;
pub mod slots;
pub mod time;
pub mod ui;
pub mod write;
