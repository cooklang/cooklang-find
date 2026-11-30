//! # cooklang-find
//!
//! A library for finding, searching, and organizing Cooklang recipe files.
//!
//! This library provides utilities for working with .cook and .menu files,
//! including:
//! - Loading recipes from files or content
//! - Searching recipes by name and content
//! - Building hierarchical directory trees of recipes
//! - Extracting and working with recipe metadata
//! - Parsing `.menu` files into structured days, meals, and items
//!   ([`Menu`]), with recipe reference scaling
//! - Companion files: the images that belong to a recipe, and where they
//!   go on a rename
//! - Resolving `@./path` references against the collection root
//! - Folder pictures: `folder.jpg` and the like inside a folder
//!
//! ## Quick Start
//!
//! ```no_run
//! use cooklang_find::{get_recipe, search, build_tree};
//! use camino::Utf8Path;
//!
//! // Load a specific recipe
//! let recipe = get_recipe(vec!["./recipes"], "pancakes")?;
//!
//! // Search for recipes
//! let results = search(Utf8Path::new("./recipes"), "chocolate")?;
//!
//! // Build a directory tree
//! let tree = build_tree("./recipes")?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## UniFFI Support
//!
//! This library includes UniFFI bindings for use on iOS and Android, behind the
//! `ffi` feature. It is enabled by default, so the mobile bindings build
//! unchanged; the `ffi` module provides simplified, FFI-safe types and functions.
//!
//! Rust-only consumers should depend on this crate with `default-features = false`
//! to avoid compiling uniffi and its bindgen chain.

// UniFFI scaffolding - must be at crate root
#[cfg(feature = "ffi")]
uniffi::setup_scaffolding!();

/// Recipe fetching utilities for loading recipes by name.
pub mod fetcher;

/// UniFFI bindings for cross-platform support (iOS, Android).
#[cfg(feature = "ffi")]
pub mod ffi;

/// Menu files: discovery by date and structured parsing.
pub mod menu;

/// Core data models for recipes and metadata.
pub mod model;

/// Recipe searching functionality.
pub mod search;

/// Recipe tree building for directory hierarchies.
pub mod tree;

mod reference;
mod walk;

pub use fetcher::{get_recipe, get_recipe_str};
pub use menu::{
    list_menus_between, list_menus_for_date, Menu, MenuItem, MenuMatch, MenuMeal, MenuSection,
};
pub use model::*;
pub use reference::resolve_reference;
pub use search::{
    filter_by_metadata, normalize_for_search, search, search_with_filter, Condition,
    MetadataFilter, OneOrMany,
};
pub use tree::{
    build_tree, count_recipes, folder_pictures, list_dir, DirEntry, DirListing, RecipeTree,
};
