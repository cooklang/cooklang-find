//! UniFFI bindings for cross-platform support (iOS, Android).
//!
//! This module provides FFI-safe types and functions for use with UniFFI.
//! Complex types are converted to simpler representations suitable for FFI.

use crate::fetcher::{get_recipe_str, FetchError};
use crate::menu::{
    list_menus_between as list_menus_between_internal,
    list_menus_for_date as list_menus_for_date_internal, Menu, MenuError, MenuItem, MenuMeal,
    MenuSection,
};
use crate::model::{
    companion_files as companion_files_internal, renamed_companions as renamed_companions_internal,
    Metadata, RecipeEntry, RecipeEntryError, StepImageCollection,
};
use crate::reference::resolve_reference as resolve_reference_internal;
use crate::search::{
    search as search_internal, search_with_filter as search_with_filter_internal, MetadataFilter,
    SearchError,
};
use crate::tree::{
    build_tree as build_tree_internal, count_recipes as count_recipes_internal,
    folder_pictures as folder_pictures_internal, list_dir as list_dir_internal, DirEntry,
    RecipeTree, TreeError,
};
use camino::{Utf8Path, Utf8PathBuf};
use std::sync::Arc;

/// FFI-safe error type that wraps all possible errors.
#[derive(Debug, Clone, uniffi::Error)]
pub enum CooklangError {
    /// Recipe not found
    NotFound { reason: String },
    /// IO error (file not found, permission denied, etc.)
    IoError { reason: String },
    /// Failed to parse recipe or metadata
    ParseError { reason: String },
    /// Invalid path provided
    InvalidPath { reason: String },
    /// Search operation failed
    SearchError { reason: String },
    /// Tree operation failed
    TreeError { reason: String },
    /// Menu listing operation failed
    MenuError { reason: String },
}

impl std::fmt::Display for CooklangError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CooklangError::NotFound { reason } => write!(f, "Not found: {}", reason),
            CooklangError::IoError { reason } => write!(f, "IO error: {}", reason),
            CooklangError::ParseError { reason } => write!(f, "Parse error: {}", reason),
            CooklangError::InvalidPath { reason } => write!(f, "Invalid path: {}", reason),
            CooklangError::SearchError { reason } => write!(f, "Search error: {}", reason),
            CooklangError::TreeError { reason } => write!(f, "Tree error: {}", reason),
            CooklangError::MenuError { reason } => write!(f, "Menu error: {}", reason),
        }
    }
}

impl std::error::Error for CooklangError {}

impl From<FetchError> for CooklangError {
    fn from(e: FetchError) -> Self {
        match e {
            FetchError::IoError(e) => CooklangError::IoError {
                reason: e.to_string(),
            },
            FetchError::RecipeEntryError(e) => e.into(),
            FetchError::InvalidPath(p) => CooklangError::NotFound {
                reason: format!("Recipe not found: {}", p),
            },
        }
    }
}

impl From<RecipeEntryError> for CooklangError {
    fn from(e: RecipeEntryError) -> Self {
        match e {
            RecipeEntryError::IoError(e) => CooklangError::IoError {
                reason: e.to_string(),
            },
            RecipeEntryError::InvalidPath(p) => CooklangError::InvalidPath {
                reason: p.to_string(),
            },
            RecipeEntryError::ParseError(msg) => CooklangError::ParseError { reason: msg },
            RecipeEntryError::MetadataError(msg) => CooklangError::ParseError { reason: msg },
        }
    }
}

impl From<SearchError> for CooklangError {
    fn from(e: SearchError) -> Self {
        CooklangError::SearchError {
            reason: e.to_string(),
        }
    }
}

impl From<TreeError> for CooklangError {
    fn from(e: TreeError) -> Self {
        CooklangError::TreeError {
            reason: e.to_string(),
        }
    }
}

impl From<MenuError> for CooklangError {
    fn from(e: MenuError) -> Self {
        CooklangError::MenuError {
            reason: e.to_string(),
        }
    }
}

/// A key-value pair for metadata entries.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MetadataEntry {
    pub key: String,
    pub value: String,
}

/// FFI-safe representation of recipe metadata.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMetadata {
    /// Recipe title if present
    pub title: Option<String>,
    /// Number of servings if present
    pub servings: Option<i64>,
    /// List of tags
    pub tags: Vec<String>,
    /// Primary image URL if present
    pub image_url: Option<String>,
    /// All metadata as JSON string for complex access
    pub raw_json: String,
}

impl From<&Metadata> for FfiMetadata {
    fn from(m: &Metadata) -> Self {
        // Convert the internal data to JSON for complex access
        let raw_json = serde_json::to_string(&m).unwrap_or_default();

        FfiMetadata {
            title: m.title().map(|s| s.to_string()),
            servings: m.servings(),
            tags: m.tags(),
            image_url: m.image_url(),
            raw_json,
        }
    }
}

/// A step image entry mapping section and step to an image path.
#[derive(Debug, Clone, uniffi::Record)]
pub struct StepImageEntry {
    /// Section number: 0 for a recipe without sections, the one-based section otherwise
    pub section: u32,
    /// Step number (1-indexed)
    pub step: u32,
    /// Path to the image
    pub image_path: String,
}

/// FFI-safe representation of step images.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiStepImages {
    /// List of all step images
    pub images: Vec<StepImageEntry>,
    /// Total count of images
    pub count: u32,
}

impl From<&StepImageCollection> for FfiStepImages {
    fn from(c: &StepImageCollection) -> Self {
        let mut images: Vec<StepImageEntry> = c
            .linear
            .iter()
            .map(|(step, path)| StepImageEntry {
                section: 0,
                step: *step as u32,
                image_path: path.clone(),
            })
            .collect();
        for (section, steps) in &c.sectioned {
            for (step, path) in steps {
                images.push(StepImageEntry {
                    section: *section as u32,
                    step: *step as u32,
                    image_path: path.clone(),
                });
            }
        }
        let count = images.len() as u32;
        FfiStepImages { images, count }
    }
}

/// FFI-safe representation of a recipe entry.
///
/// This is the main type for representing recipes across the FFI boundary.
#[derive(uniffi::Object)]
pub struct FfiRecipeEntry {
    inner: RecipeEntry,
}

#[uniffi::export]
impl FfiRecipeEntry {
    /// Returns the name of the recipe.
    pub fn name(&self) -> Option<String> {
        self.inner.name().clone()
    }

    /// Returns the file path if this recipe is backed by a file.
    pub fn path(&self) -> Option<String> {
        self.inner.path().map(|p| p.to_string())
    }

    /// Returns the file name if this recipe is backed by a file.
    pub fn file_name(&self) -> Option<String> {
        self.inner.file_name()
    }

    /// Returns the full content of the recipe.
    pub fn content(&self) -> Result<String, CooklangError> {
        self.inner.content().map_err(|e| e.into())
    }

    /// Returns the recipe's metadata.
    pub fn metadata(&self) -> FfiMetadata {
        FfiMetadata::from(self.inner.metadata())
    }

    /// Returns the recipe's tags.
    pub fn tags(&self) -> Vec<String> {
        self.inner.tags()
    }

    /// Returns the URL or path to the recipe's title image.
    pub fn title_image(&self) -> Option<String> {
        self.inner.title_image().clone()
    }

    /// Returns all step images for the recipe.
    pub fn step_images(&self) -> FfiStepImages {
        FfiStepImages::from(self.inner.step_images())
    }

    /// The title image and every step image next to this recipe, title
    /// first, then `Name.N.ext` by step, then `Name.S.N.ext` by section and
    /// step. Never a referenced recipe. Empty for content-based entries.
    pub fn companion_files(&self) -> Vec<String> {
        self.inner
            .companion_files()
            .into_iter()
            .map(|p| p.to_string())
            .collect()
    }

    /// Returns true if this is a menu file (.menu) rather than a recipe (.cook).
    pub fn is_menu(&self) -> bool {
        self.inner.is_menu()
    }

    /// Gets a step image by section and step number.
    ///
    /// For linear recipes (no sections), use section = 0.
    /// Steps are one-indexed (first step is 1).
    pub fn get_step_image(&self, section: u32, step: u32) -> Option<String> {
        self.inner
            .step_images()
            .get(section as usize, step as usize)
            .cloned()
    }

    /// Gets a specific metadata value by key as a JSON string.
    pub fn get_metadata_value(&self, key: String) -> Option<String> {
        self.inner
            .metadata()
            .get(&key)
            .map(|v| serde_json::to_string(v).unwrap_or_default())
    }

    /// Returns every file this recipe depends on: its companion images, the
    /// recipes and menus it references (resolved against `base_dir`, the
    /// collection root), and recursively theirs.
    pub fn related_files(&self, base_dir: String) -> Vec<String> {
        self.inner
            .related_files(Utf8Path::new(&base_dir))
            .into_iter()
            .map(|p| p.to_string())
            .collect()
    }
}

impl FfiRecipeEntry {
    fn new(entry: RecipeEntry) -> Self {
        FfiRecipeEntry { inner: entry }
    }
}

/// FFI-safe representation of a tree node.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiTreeNode {
    /// Name of the node (directory or recipe name)
    pub name: String,
    /// Full path to this node
    pub path: String,
    /// True if this node has a recipe
    pub has_recipe: bool,
    /// Names of child nodes
    pub children: Vec<String>,
    /// Number of recipes in this subtree, however deeply nested.
    ///
    /// A recipe node reports `1`; a directory node reports every recipe it
    /// holds, including those in its subdirectories.
    pub recipe_count: u32,
}

/// FFI-safe representation of a recipe tree.
#[derive(uniffi::Object)]
pub struct FfiRecipeTree {
    inner: RecipeTree,
}

#[uniffi::export]
impl FfiRecipeTree {
    /// Returns the root node information.
    pub fn root(&self) -> FfiTreeNode {
        tree_to_node(&self.inner)
    }

    /// Returns all nodes in the tree as a flat list.
    pub fn all_nodes(&self) -> Vec<FfiTreeNode> {
        let mut nodes = Vec::new();
        collect_nodes(&self.inner, &mut nodes);
        nodes
    }

    /// Returns all recipes in the tree.
    pub fn all_recipes(&self) -> Vec<Arc<FfiRecipeEntry>> {
        let mut recipes = Vec::new();
        collect_recipes(&self.inner, &mut recipes);
        recipes
    }

    /// Gets a child node by name from the root.
    pub fn get_child(&self, name: String) -> Option<FfiTreeNode> {
        self.inner.children.get(&name).map(tree_to_node)
    }

    /// Gets the recipe at the root level if present.
    pub fn recipe(&self) -> Option<Arc<FfiRecipeEntry>> {
        self.inner
            .recipe
            .as_ref()
            .map(|r| Arc::new(FfiRecipeEntry::new(r.clone())))
    }

    /// Gets a recipe by path components (e.g., ["breakfast", "pancakes"]).
    pub fn get_recipe_at_path(&self, path: Vec<String>) -> Option<Arc<FfiRecipeEntry>> {
        let mut current = &self.inner;
        for component in &path {
            current = current.children.get(component)?;
        }
        current
            .recipe
            .as_ref()
            .map(|r| Arc::new(FfiRecipeEntry::new(r.clone())))
    }
}

fn tree_to_node(tree: &RecipeTree) -> FfiTreeNode {
    FfiTreeNode {
        name: tree.name.clone(),
        path: tree.path.to_string(),
        has_recipe: tree.recipe.is_some(),
        children: tree.children.keys().cloned().collect(),
        recipe_count: tree.recipe_count() as u32,
    }
}

fn collect_nodes(tree: &RecipeTree, nodes: &mut Vec<FfiTreeNode>) {
    nodes.push(tree_to_node(tree));
    for child in tree.children.values() {
        collect_nodes(child, nodes);
    }
}

fn collect_recipes(tree: &RecipeTree, recipes: &mut Vec<Arc<FfiRecipeEntry>>) {
    if let Some(recipe) = &tree.recipe {
        recipes.push(Arc::new(FfiRecipeEntry::new(recipe.clone())));
    }
    for child in tree.children.values() {
        collect_recipes(child, recipes);
    }
}

/// FFI-safe representation of one child of a listed directory.
#[derive(uniffi::Enum)]
pub enum FfiDirEntry {
    /// A .cook/.menu file directly in the listed directory.
    Recipe { recipe: Arc<FfiRecipeEntry> },
    /// A subdirectory, with the number of recipes it holds however deeply
    /// nested, and its own pictures (`folder.jpg` and the like), best first.
    Folder {
        name: String,
        path: String,
        recipe_count: u32,
        pictures: Vec<String>,
    },
}

/// FFI-safe representation of a one-level directory listing.
#[derive(uniffi::Record)]
pub struct FfiDirListing {
    /// The directory that was listed
    pub path: String,
    /// Its recipes and subfolders, sorted by file name
    pub entries: Vec<FfiDirEntry>,
    /// The listed directory's own pictures, best first; at the top of a
    /// collection, the collection's picture
    pub pictures: Vec<String>,
}

/// A companion file's current path and where it goes when its recipe is
/// renamed or moved.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiRenamedFile {
    pub from: String,
    pub to: String,
}

/// A menu file found by `list_menus_between`, with its parsed content.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMenuMatch {
    /// Path of the `.menu` file
    pub path: String,
    /// Parsed menu; scales are not resolved
    pub menu: FfiMenu,
}

/// FFI-safe representation of a parsed `.menu` file.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMenu {
    /// Frontmatter title, else the file name
    pub name: String,
    /// Menu frontmatter
    pub metadata: FfiMetadata,
    /// Sections (usually days) in file order
    pub sections: Vec<FfiMenuSection>,
    /// Distinct section dates in file order
    pub dates: Vec<String>,
    /// Earliest section date
    pub first_date: Option<String>,
    /// Latest section date
    pub last_date: Option<String>,
    /// Recipe references, deduplicated by path, in first-seen order.
    ///
    /// Each path keeps its first occurrence's quantity and scale. Iterate
    /// `sections` for every occurrence's own scale (e.g. shopping lists).
    pub recipe_references: Vec<FfiMenuItem>,
}

/// A section (usually a day) of a menu.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMenuSection {
    /// Header text; `None` for content before the first header
    pub name: Option<String>,
    /// First `YYYY-MM-DD` in the header
    pub date: Option<String>,
    /// Meals in file order
    pub meals: Vec<FfiMenuMeal>,
}

/// A meal within a menu section.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMenuMeal {
    /// e.g. "Breakfast"; `None` for items before the first meal heading
    pub meal_type: Option<String>,
    /// Time as written, `H:MM` or `HH:MM`, from a heading like `Breakfast (08:30):`
    pub time: Option<String>,
    /// Items in file order
    pub items: Vec<FfiMenuItem>,
}

/// One entry of a menu meal.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiMenuItem {
    /// A reference to another recipe
    RecipeReference {
        name: String,
        path: String,
        quantity: Option<String>,
        unit: Option<String>,
        scale: Option<f64>,
        /// Marked optional (`@?./Desserts/Cake{}`)
        optional: bool,
    },
    /// A loose ingredient
    Ingredient {
        name: String,
        quantity: Option<String>,
        unit: Option<String>,
    },
    /// Connecting text
    Text { text: String },
    /// A `-- comment`, or a `> note` line (consecutive ones make one note)
    Note { text: String },
    /// Separates items written on different lines of the same meal
    LineBreak,
}

impl From<&MenuItem> for FfiMenuItem {
    fn from(item: &MenuItem) -> Self {
        match item.clone() {
            MenuItem::RecipeReference {
                name,
                path,
                quantity,
                unit,
                scale,
                optional,
            } => FfiMenuItem::RecipeReference {
                name,
                path,
                quantity,
                unit,
                scale,
                optional,
            },
            MenuItem::Ingredient {
                name,
                quantity,
                unit,
            } => FfiMenuItem::Ingredient {
                name,
                quantity,
                unit,
            },
            MenuItem::Text { text } => FfiMenuItem::Text { text },
            MenuItem::Note { text } => FfiMenuItem::Note { text },
            MenuItem::LineBreak => FfiMenuItem::LineBreak,
        }
    }
}

impl From<&MenuMeal> for FfiMenuMeal {
    fn from(meal: &MenuMeal) -> Self {
        FfiMenuMeal {
            meal_type: meal.meal_type.clone(),
            time: meal.time.clone(),
            items: meal.items.iter().map(FfiMenuItem::from).collect(),
        }
    }
}

impl From<&MenuSection> for FfiMenuSection {
    fn from(section: &MenuSection) -> Self {
        FfiMenuSection {
            name: section.name.clone(),
            date: section.date.clone(),
            meals: section.meals.iter().map(FfiMenuMeal::from).collect(),
        }
    }
}

impl From<&Menu> for FfiMenu {
    fn from(menu: &Menu) -> Self {
        let range = menu.date_range();
        FfiMenu {
            name: menu.name.clone(),
            metadata: FfiMetadata::from(&menu.metadata),
            sections: menu.sections.iter().map(FfiMenuSection::from).collect(),
            dates: menu.dates().into_iter().map(str::to_string).collect(),
            first_date: range.map(|(first, _)| first.to_string()),
            last_date: range.map(|(_, last)| last.to_string()),
            recipe_references: menu
                .recipe_references()
                .into_iter()
                .map(FfiMenuItem::from)
                .collect(),
        }
    }
}

// ============================================================================
// Exported FFI Functions
// ============================================================================

/// Loads a recipe by name from the specified directories.
///
/// Searches through the provided directories in order for a recipe file
/// matching the given name. Automatically handles .cook and .menu extensions.
///
/// # Arguments
/// * `base_dirs` - List of directory paths to search
/// * `name` - Recipe name to search for (with or without extension)
///
/// # Returns
/// The recipe if found, or an error.
#[uniffi::export]
pub fn get_recipe(
    base_dirs: Vec<String>,
    name: String,
) -> Result<Arc<FfiRecipeEntry>, CooklangError> {
    let entry = get_recipe_str(base_dirs, &name)?;
    Ok(Arc::new(FfiRecipeEntry::new(entry)))
}

/// Creates a recipe from file content.
///
/// Useful for creating recipes from sources other than files,
/// such as network responses or programmatically generated content.
///
/// # Arguments
/// * `content` - The full recipe content including any YAML frontmatter
/// * `name` - Optional name for the recipe
///
/// # Returns
/// The recipe entry, or an error if parsing fails.
#[uniffi::export]
pub fn recipe_from_content(
    content: String,
    name: Option<String>,
) -> Result<Arc<FfiRecipeEntry>, CooklangError> {
    let entry = RecipeEntry::from_content(content, name)?;
    Ok(Arc::new(FfiRecipeEntry::new(entry)))
}

/// Creates a recipe from a file path.
///
/// # Arguments
/// * `path` - The path to the recipe file
///
/// # Returns
/// The recipe entry, or an error if loading fails.
#[uniffi::export]
pub fn recipe_from_path(path: String) -> Result<Arc<FfiRecipeEntry>, CooklangError> {
    let entry = RecipeEntry::from_path(path.into())?;
    Ok(Arc::new(FfiRecipeEntry::new(entry)))
}

/// Searches for recipes matching a query string.
///
/// Performs full-text search across recipe filenames and contents
/// in the specified directory and subdirectories.
///
/// # Arguments
/// * `base_dir` - Root directory to search in
/// * `query` - Search query (can contain multiple space-separated terms)
///
/// # Returns
/// List of matching recipes sorted by relevance.
#[uniffi::export]
pub fn search(base_dir: String, query: String) -> Result<Vec<Arc<FfiRecipeEntry>>, CooklangError> {
    let results = search_internal(Utf8Path::new(&base_dir), &query)?;
    Ok(results
        .into_iter()
        .map(|r| Arc::new(FfiRecipeEntry::new(r)))
        .collect())
}

/// Searches for recipes matching a query string, keeping only those whose
/// frontmatter also satisfies a metadata filter.
///
/// This is the FFI entry point for the metadata-only search API: rather than
/// exposing the filter grammar as a set of FFI types (which would need to be
/// kept in lockstep across every platform binding), it takes the filter as
/// the same JSON string documented on [`crate::MetadataFilter`] — e.g.
/// `{"where": {"source": {"contains": "koreanbapsang"}}}`. An empty
/// `query` behaves like a pure metadata filter (see
/// [`crate::filter_by_metadata`]): nothing but frontmatter is read, and no
/// relevance scoring is performed.
///
/// # Arguments
/// * `base_dir` - Root directory to search in
/// * `query` - Search query (can be empty for a metadata-only filter)
/// * `filter_json` - The metadata filter, as JSON (see [`crate::MetadataFilter`])
///
/// # Returns
/// List of matching recipes, in `search`'s relevance order if `query` is
/// non-empty, or sorted by path otherwise. An invalid `filter_json` is
/// reported as `CooklangError::ParseError`.
#[uniffi::export]
pub fn search_with_metadata_filter(
    base_dir: String,
    query: String,
    filter_json: String,
) -> Result<Vec<Arc<FfiRecipeEntry>>, CooklangError> {
    let filter =
        MetadataFilter::from_json(&filter_json).map_err(|e| CooklangError::ParseError {
            reason: format!("Invalid metadata filter JSON: {e}"),
        })?;
    let results = search_with_filter_internal(Utf8Path::new(&base_dir), &query, &filter)?;
    Ok(results
        .into_iter()
        .map(|r| Arc::new(FfiRecipeEntry::new(r)))
        .collect())
}

/// Lists menu files that have a section header containing the given date.
///
/// Only `.menu` files are scanned; a file is included if any of its section
/// headers contains the `date` substring. The date is matched literally — the
/// caller supplies it (for example, the host app's local "today" or "tomorrow").
///
/// # Arguments
/// * `base_dirs` - Root directories to scan
/// * `date` - The date string to match (e.g. "2026-06-24")
///
/// # Returns
/// List of matching menu recipes.
#[uniffi::export]
pub fn list_menus_for_date(
    base_dirs: Vec<String>,
    date: String,
) -> Result<Vec<Arc<FfiRecipeEntry>>, CooklangError> {
    let dirs: Vec<Utf8PathBuf> = base_dirs.into_iter().map(Utf8PathBuf::from).collect();
    let results = list_menus_for_date_internal(&dirs, &date)?;
    Ok(results
        .into_iter()
        .map(|r| Arc::new(FfiRecipeEntry::new(r)))
        .collect())
}

/// Lists menu files with a section dated between `from` and `to`
/// (inclusive), each with its parsed menu, in one walk.
///
/// A section's date is the first `YYYY-MM-DD` in its header; dates compare
/// as strings. Each file is read once and no referenced recipe is opened
/// (scales are not resolved). Pass the same date twice for a single day.
///
/// # Arguments
/// * `base_dirs` - Root directories to scan
/// * `from` - First date of the range (e.g. "2026-06-24")
/// * `to` - Last date of the range (e.g. "2026-06-25")
///
/// # Returns
/// The matching menus with their paths.
#[uniffi::export]
pub fn list_menus_between(
    base_dirs: Vec<String>,
    from: String,
    to: String,
) -> Result<Vec<FfiMenuMatch>, CooklangError> {
    let dirs: Vec<Utf8PathBuf> = base_dirs.into_iter().map(Utf8PathBuf::from).collect();
    Ok(list_menus_between_internal(&dirs, &from, &to)?
        .iter()
        .map(|m| FfiMenuMatch {
            path: m.path.to_string(),
            menu: FfiMenu::from(&m.menu),
        })
        .collect())
}

/// Parses a `.menu` file and resolves its recipe reference scales.
///
/// Reference paths resolve against `base_dirs` (the library root), not the
/// menu's own folder; each is looked up as `<path>.cook`, then
/// `<path>.menu` (or as-is when the path already ends in `.menu`). A fixed quantity (`{=2}`) is still multiplied by `scale`,
/// matching CookCLI. Missing recipes or metadata fall back silently to the
/// raw quantity.
///
/// # Arguments
/// * `path` - Path to the `.menu` file
/// * `base_dirs` - Directories to look up referenced recipes in
/// * `scale` - Multiplier applied to the whole menu (1.0 for as written);
///   must be finite and greater than 0
///
/// # Returns
/// The parsed menu, or `CooklangError::MenuError` if `scale` is invalid or
/// the file isn't a menu, or an error if the file cannot be read.
#[uniffi::export]
pub fn parse_menu(
    path: String,
    base_dirs: Vec<String>,
    scale: f64,
) -> Result<FfiMenu, CooklangError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(CooklangError::MenuError {
            reason: format!("Menu scale must be a finite number greater than 0, got {scale}"),
        });
    }
    let entry = RecipeEntry::from_path(path.clone().into())?;
    let mut menu = entry.menu().ok_or_else(|| CooklangError::MenuError {
        reason: format!("Not a menu file: {path}"),
    })??;
    let dirs: Vec<Utf8PathBuf> = base_dirs.into_iter().map(Utf8PathBuf::from).collect();
    menu.resolve_scales(&dirs, scale);
    Ok(FfiMenu::from(&menu))
}

/// Parses menu content without resolving recipe reference scales.
///
/// # Arguments
/// * `content` - The menu text, including any YAML frontmatter
/// * `name` - Name to use when the frontmatter has no title
#[uniffi::export]
pub fn parse_menu_content(content: String, name: String) -> FfiMenu {
    FfiMenu::from(&Menu::parse(&content, &name))
}

/// Builds a hierarchical tree of all recipes in a directory.
///
/// Recursively scans the directory for .cook and .menu files,
/// organizing them into a tree structure mirroring the filesystem.
///
/// # Arguments
/// * `base_dir` - Root directory to build the tree from
///
/// # Returns
/// The recipe tree, or an error.
#[uniffi::export]
pub fn build_tree(base_dir: String) -> Result<Arc<FfiRecipeTree>, CooklangError> {
    let tree = build_tree_internal(&base_dir)?;
    Ok(Arc::new(FfiRecipeTree { inner: tree }))
}

/// Lists the recipes and subfolders directly inside a directory.
///
/// No file is opened: recipes at this level are listed by name, and each
/// one reads its frontmatter the first time `name()`, `metadata()`,
/// `titleImage()` or `tags()` is called on it. `path()`, `fileName()` and
/// `isMenu()` never touch the file. Subfolders are counted by file name,
/// and come with their folder pictures (see `folder_pictures`), as does the
/// listed directory. Use this instead of `build_tree` to show one folder.
///
/// # Arguments
/// * `dir` - Directory to list
///
/// # Returns
/// The listing, or an error.
#[uniffi::export]
pub fn list_dir(dir: String) -> Result<FfiDirListing, CooklangError> {
    let listing = list_dir_internal(&dir)?;
    Ok(FfiDirListing {
        path: listing.path.to_string(),
        entries: listing
            .entries
            .into_iter()
            .map(|entry| match entry {
                DirEntry::Recipe(recipe) => FfiDirEntry::Recipe {
                    recipe: Arc::new(FfiRecipeEntry::new(recipe)),
                },
                DirEntry::Folder {
                    name,
                    path,
                    recipe_count,
                    pictures,
                } => FfiDirEntry::Folder {
                    name,
                    path: path.to_string(),
                    recipe_count: recipe_count as u32,
                    pictures: strings(pictures),
                },
            })
            .collect(),
        pictures: strings(listing.pictures),
    })
}

/// A folder's own pictures, best first: the files directly inside `dir`
/// named `folder` with a picture extension (jpg, jpeg, png, webp, heic, in
/// that order), name and extension in any ASCII case, so `Folder.JPG`
/// counts. Paths keep the file's own spelling. Hidden files, directories and
/// `folder.1.jpg` never count. Take the first one the app can draw. Opens no
/// file; empty when the folder has none or can't be read. `list_dir` gives
/// the same for each subfolder without another read.
#[uniffi::export]
pub fn folder_pictures(dir: String) -> Vec<String> {
    strings(folder_pictures_internal(&dir))
}

fn strings(paths: Vec<Utf8PathBuf>) -> Vec<String> {
    paths.into_iter().map(|p| p.to_string()).collect()
}

/// Counts the recipes under a directory, however deeply nested, without
/// opening any of them.
///
/// # Arguments
/// * `dir` - Directory to count recipes in
///
/// # Returns
/// The number of .cook/.menu files, or an error.
#[uniffi::export]
pub fn count_recipes(dir: String) -> Result<u32, CooklangError> {
    Ok(count_recipes_internal(&dir)? as u32)
}

/// Lists the images that belong to the recipe at `recipe_path`: `Name.ext`
/// (title), `Name.N.ext` (step N, no sections) and `Name.S.N.ext` (section
/// S, step N), one-based, extensions jpg/jpeg/png/webp/heic in any case.
/// Title first, then `Name.N.ext` by step, then `Name.S.N.ext` by section and
/// step; every extension variant of a slot is included. Opens no file. Empty
/// when the folder cannot be read.
#[uniffi::export]
pub fn companion_files(recipe_path: String) -> Vec<String> {
    companion_files_internal(Utf8Path::new(&recipe_path))
        .into_iter()
        .map(|p| p.to_string())
        .collect()
}

/// For each companion of the recipe at `from`, where it goes when the
/// recipe moves to `to` (a `.cook` or `.menu` file path): old stem replaced
/// by the new stem, in `to`'s folder. A companion that would not move is
/// not listed, so the list is empty when `from == to`. The caller performs
/// the moves; nothing at the destination is checked.
#[uniffi::export]
pub fn renamed_companions(from: String, to: String) -> Vec<FfiRenamedFile> {
    renamed_companions_internal(Utf8Path::new(&from), Utf8Path::new(&to))
        .into_iter()
        .map(|r| FfiRenamedFile {
            from: r.from.to_string(),
            to: r.to.to_string(),
        })
        .collect()
}

/// Resolves a `@./path` reference against the collection root: `.` and
/// `..` segments are normalised, a path leaving the root resolves to nothing, a
/// `.cook`/`.menu` suffix is tried as written, then `<path>.cook` and
/// `<path>.menu`, with the extension matched in any letter case. The first
/// existing file, if any.
#[uniffi::export]
pub fn resolve_reference(base_dir: String, reference: String) -> Option<String> {
    resolve_reference_internal(Utf8Path::new(&base_dir), &reference).map(|p| p.to_string())
}

/// Returns the library version.
#[uniffi::export]
pub fn library_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use indoc::indoc;
    use std::fs;
    use tempfile::TempDir;

    fn create_test_recipe(dir: &str, name: &str, content: &str) -> String {
        let path = format!("{}/{}.cook", dir, name);
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn test_recipe_from_content() {
        let content = indoc! {r#"
            ---
            title: Test Recipe
            servings: 4
            tags: [breakfast, easy]
            ---

            Add @eggs{2} and mix"#};

        let recipe = recipe_from_content(content.to_string(), None).unwrap();
        assert_eq!(recipe.name(), Some("Test Recipe".to_string()));
        assert_eq!(recipe.metadata().servings, Some(4));
        assert_eq!(recipe.tags(), vec!["breakfast", "easy"]);
    }

    #[test]
    fn test_search_recipes() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();

        create_test_recipe(
            temp_path,
            "pancakes",
            indoc! {r#"
            ---
            title: Fluffy Pancakes
            ---

            Mix and cook"#},
        );

        create_test_recipe(
            temp_path,
            "waffles",
            indoc! {r#"
            ---
            title: Crispy Waffles
            ---

            Make waffles"#},
        );

        let results = search(temp_path.to_string(), "pancakes".to_string()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name(), Some("Fluffy Pancakes".to_string()));
    }

    #[test]
    fn test_search_with_metadata_filter() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();

        create_test_recipe(
            temp_path,
            "kimchi_stew",
            indoc! {r#"
            ---
            title: Kimchi Stew
            cuisine: Korean
            ---

            Simmer @kimchi{200%g}"#},
        );

        create_test_recipe(
            temp_path,
            "ramen",
            indoc! {r#"
            ---
            title: Ramen
            cuisine: Japanese
            ---

            Simmer @kimchi{200%g}"#},
        );

        // A blank query is metadata-only: content ("kimchi") is shared by
        // both recipes, but only one satisfies the filter.
        let results = search_with_metadata_filter(
            temp_path.to_string(),
            "".to_string(),
            r#"{"where": {"cuisine": {"equals": "Korean"}}}"#.to_string(),
        )
        .unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name(), Some("Kimchi Stew".to_string()));

        // A non-blank query still scores by content/filename, filtered by
        // metadata on top.
        let results = search_with_metadata_filter(
            temp_path.to_string(),
            "kimchi".to_string(),
            r#"{"where": {"cuisine": {"equals": "Japanese"}}}"#.to_string(),
        )
        .unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name(), Some("Ramen".to_string()));
    }

    #[test]
    fn test_search_with_metadata_filter_reports_bad_filter_json() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();

        let result = search_with_metadata_filter(
            temp_path.to_string(),
            "".to_string(),
            "not json".to_string(),
        );
        assert!(matches!(result, Err(CooklangError::ParseError { .. })));
    }

    #[test]
    fn test_build_tree() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();

        // Create nested structure
        let breakfast_dir = format!("{}/breakfast", temp_path);
        fs::create_dir_all(&breakfast_dir).unwrap();

        create_test_recipe(
            &breakfast_dir,
            "pancakes",
            indoc! {r#"
            ---
            title: Pancakes
            ---

            Make pancakes"#},
        );

        let tree = build_tree(temp_path.to_string()).unwrap();
        let nodes = tree.all_nodes();
        assert!(nodes.len() >= 2); // At least root and breakfast directory

        let recipes = tree.all_recipes();
        assert_eq!(recipes.len(), 1);
    }

    #[test]
    fn test_tree_node_reports_recursive_recipe_count() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();

        // "household" holds no recipe of its own, only a subdirectory that does.
        let laundry_dir = format!("{}/household/laundry", temp_path);
        fs::create_dir_all(&laundry_dir).unwrap();
        create_test_recipe(&laundry_dir, "detergent", "Mix detergent");
        create_test_recipe(&laundry_dir, "softener", "Mix softener");

        let tree = build_tree(temp_path.to_string()).unwrap();

        let household = tree.get_child("household".to_string()).unwrap();
        assert!(!household.has_recipe);
        assert_eq!(household.recipe_count, 2);
        assert_eq!(tree.root().recipe_count, 2);
    }

    #[test]
    fn test_list_dir_reads_recipes_on_first_access() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();
        let path = create_test_recipe(temp_path, "pancakes", "---\ntitle: Listed\n---\n");

        let listing = list_dir(temp_path.to_string()).unwrap();
        // Changed after listing: the entry hasn't read the file yet.
        fs::write(&path, "---\ntitle: Read later\n---\n").unwrap();

        let FfiDirEntry::Recipe { recipe } = &listing.entries[0] else {
            panic!("expected the pancakes recipe");
        };
        assert_eq!(recipe.file_name(), Some("pancakes.cook".to_string()));
        assert!(!recipe.is_menu());
        assert_eq!(recipe.name(), Some("Read later".to_string()));
        assert_eq!(recipe.metadata().title, Some("Read later".to_string()));
    }

    #[test]
    fn test_list_dir() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();

        create_test_recipe(
            temp_path,
            "pancakes",
            indoc! {r#"
            ---
            title: Pancakes
            ---

            Make pancakes"#},
        );
        let laundry_dir = format!("{}/household/laundry", temp_path);
        fs::create_dir_all(&laundry_dir).unwrap();
        create_test_recipe(&laundry_dir, "detergent", "Mix detergent");
        create_test_recipe(&laundry_dir, "softener", "Mix softener");
        // Joined as the library joins them, so the test also holds on Windows.
        let household = Utf8Path::new(temp_path).join("household");
        let household_picture = household.join("Folder.JPG").to_string();
        fs::write(&household_picture, "image").unwrap();
        let root_picture = Utf8Path::new(temp_path).join("folder.png").to_string();
        fs::write(&root_picture, "image").unwrap();

        let listing = list_dir(temp_path.to_string()).unwrap();

        assert_eq!(listing.path, temp_path);
        assert_eq!(listing.pictures, vec![root_picture]);
        assert_eq!(listing.entries.len(), 2);
        match &listing.entries[0] {
            FfiDirEntry::Folder {
                name,
                recipe_count,
                pictures,
                ..
            } => {
                assert_eq!(name, "household");
                assert_eq!(*recipe_count, 2);
                assert_eq!(pictures, &vec![household_picture.clone()]);
            }
            FfiDirEntry::Recipe { .. } => panic!("expected the household folder"),
        }
        match &listing.entries[1] {
            FfiDirEntry::Recipe { recipe } => {
                assert_eq!(recipe.name(), Some("Pancakes".to_string()))
            }
            FfiDirEntry::Folder { .. } => panic!("expected the pancakes recipe"),
        }
        assert_eq!(count_recipes(temp_path.to_string()).unwrap(), 3);
        assert_eq!(
            folder_pictures(household.to_string()),
            vec![household_picture]
        );
        assert!(folder_pictures(laundry_dir).is_empty());
    }

    #[test]
    fn test_step_images_conversion_keeps_section_one() {
        let mut collection = StepImageCollection::default();
        collection.linear.insert(1, "/r/Pasta.1.jpg".to_string());
        collection.linear.insert(3, "/r/Pasta.3.jpg".to_string());
        collection
            .sectioned
            .entry(1)
            .or_default()
            .insert(2, "/r/Pasta.1.2.jpg".to_string());

        let ffi_images = FfiStepImages::from(&collection);
        assert_eq!(ffi_images.count, 3);
        let listed: Vec<(u32, u32)> = ffi_images
            .images
            .iter()
            .map(|i| (i.section, i.step))
            .collect();
        assert_eq!(listed, vec![(0, 1), (0, 3), (1, 2)]);
    }

    #[test]
    fn test_library_version() {
        let version = library_version();
        assert!(!version.is_empty());
        assert_eq!(version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn test_related_files_ffi() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();

        let sauces_dir = format!("{}/sauces", temp_path);
        fs::create_dir_all(&sauces_dir).unwrap();

        // Referenced recipe with image
        create_test_recipe(&sauces_dir, "Hollandaise", "Melt @butter{100%g}");
        fs::write(format!("{}/Hollandaise.jpg", sauces_dir), b"").unwrap();

        // Main recipe
        let path = create_test_recipe(
            temp_path,
            "EggsBenedict",
            "Pour @./sauces/Hollandaise{150%g} over eggs.",
        );

        let recipe = recipe_from_path(path).unwrap();
        let files = recipe.related_files(temp_path.to_string());

        assert_eq!(files.len(), 2);
        assert!(files.iter().any(|f| f.ends_with("Hollandaise.cook")));
        assert!(files.iter().any(|f| f.ends_with("Hollandaise.jpg")));
    }

    #[test]
    fn test_list_menus_between() {
        let temp_dir = TempDir::new().unwrap();
        let dir = temp_dir.path().to_str().unwrap();
        let path = format!("{dir}/week.menu");
        fs::write(&path, "= Mon (2026-06-24)\n= Tue (2026-06-25)\n").unwrap();
        fs::write(format!("{dir}/later.menu"), "= 2026-07-01\n").unwrap();

        let matches = list_menus_between(
            vec![dir.to_string()],
            "2026-06-25".into(),
            "2026-06-26".into(),
        )
        .unwrap();

        assert_eq!(matches.len(), 1);
        assert_eq!(Utf8Path::new(&matches[0].path), Utf8Path::new(&path));
        assert_eq!(matches[0].menu.name, "week");
        assert_eq!(matches[0].menu.first_date.as_deref(), Some("2026-06-24"));
        assert_eq!(matches[0].menu.last_date.as_deref(), Some("2026-06-25"));
    }

    #[test]
    fn test_parse_menu_content() {
        let content = indoc! {r"
            ---
            title: Week
            ---
            = Mon (2026-03-09)
            Dinner (19:00):
            - @./Mains/Risotto{2} with @parmesan{30%g}
            -- grate fresh
            = Tue (2026-03-10)
            Dinner:
            - @./Mains/Risotto{}
        "};

        let menu = parse_menu_content(content.to_string(), "fallback".to_string());

        assert_eq!(menu.name, "Week");
        assert_eq!(menu.dates, vec!["2026-03-09", "2026-03-10"]);
        assert_eq!(menu.first_date.as_deref(), Some("2026-03-09"));
        assert_eq!(menu.last_date.as_deref(), Some("2026-03-10"));
        assert_eq!(menu.recipe_references.len(), 1);
        let meal = &menu.sections[0].meals[0];
        assert_eq!(meal.meal_type.as_deref(), Some("Dinner"));
        assert_eq!(meal.time.as_deref(), Some("19:00"));
        assert!(matches!(
            &meal.items[0],
            FfiMenuItem::RecipeReference { path, quantity, scale: None, .. }
                if path == "Mains/Risotto" && quantity.as_deref() == Some("2")
        ));
        assert!(matches!(&meal.items[3], FfiMenuItem::LineBreak));
        assert!(matches!(&meal.items[4], FfiMenuItem::Note { text } if text == "grate fresh"));
    }

    #[test]
    fn test_parse_menu_resolves_scales() {
        let temp_dir = TempDir::new().unwrap();
        let dir = temp_dir.path().to_str().unwrap();
        create_test_recipe(dir, "Pancakes", "---\nservings: 2\n---\n@flour{}\n");
        let menu_path = format!("{dir}/week.menu");
        fs::write(&menu_path, "= Day 1\n@./Pancakes{6%servings}\n").unwrap();

        let menu = parse_menu(menu_path, vec![dir.to_string()], 1.0).unwrap();

        assert!(matches!(
            &menu.recipe_references[0],
            FfiMenuItem::RecipeReference { scale: Some(s), .. } if (s - 3.0).abs() < 1e-9
        ));
    }

    #[test]
    fn test_parse_menu_rejects_invalid_scale() {
        let temp_dir = TempDir::new().unwrap();
        let dir = temp_dir.path().to_str().unwrap();
        let menu_path = format!("{dir}/week.menu");
        fs::write(&menu_path, "= Day 1\n@./Pancakes{2}\n").unwrap();

        for scale in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0] {
            let result = parse_menu(menu_path.clone(), vec![dir.to_string()], scale);
            assert!(
                matches!(result, Err(CooklangError::MenuError { .. })),
                "scale {scale}"
            );
        }
    }

    #[test]
    fn test_parse_menu_rejects_recipe_files() {
        let temp_dir = TempDir::new().unwrap();
        let dir = temp_dir.path().to_str().unwrap();
        let path = create_test_recipe(dir, "Pancakes", "@flour{}\n");

        let result = parse_menu(path, vec![dir.to_string()], 1.0);

        assert!(matches!(result, Err(CooklangError::MenuError { .. })));
    }

    #[test]
    fn test_companion_files_ffi() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();
        let path = create_test_recipe(temp_path, "Pasta", "Boil");
        fs::write(format!("{temp_path}/Pasta.JPG"), b"").unwrap();
        fs::write(format!("{temp_path}/Pasta.1.2.png"), b"").unwrap();

        let expected = vec![
            Utf8Path::new(temp_path).join("Pasta.JPG").to_string(),
            Utf8Path::new(temp_path).join("Pasta.1.2.png").to_string(),
        ];
        assert_eq!(companion_files(path.clone()), expected);
        assert_eq!(recipe_from_path(path).unwrap().companion_files(), expected);
        assert!(companion_files(
            Utf8Path::new(temp_path)
                .join("missing")
                .join("X.cook")
                .to_string()
        )
        .is_empty());
    }

    #[test]
    fn test_renamed_companions_ffi() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();
        let path = create_test_recipe(temp_path, "Pasta", "Boil");
        fs::write(format!("{temp_path}/Pasta.1.jpg"), b"").unwrap();

        let renamed = renamed_companions(
            path,
            Utf8Path::new(temp_path).join("Noodles.cook").to_string(),
        );
        assert_eq!(renamed.len(), 1);
        assert_eq!(
            renamed[0].from,
            Utf8Path::new(temp_path).join("Pasta.1.jpg").to_string()
        );
        assert_eq!(
            renamed[0].to,
            Utf8Path::new(temp_path).join("Noodles.1.jpg").to_string()
        );
    }

    #[test]
    fn test_resolve_reference_ffi() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();
        create_test_recipe(temp_path, "Pesto", "Blend");

        assert_eq!(
            resolve_reference(temp_path.to_string(), "./Pesto".to_string()),
            Some(Utf8Path::new(temp_path).join("Pesto.cook").to_string())
        );
        assert_eq!(
            resolve_reference(temp_path.to_string(), "../Pesto".to_string()),
            None
        );
    }

    #[test]
    fn test_get_step_image_section_numbers() {
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path().to_str().unwrap();
        let path = create_test_recipe(temp_path, "Pasta", "Boil");
        fs::write(format!("{temp_path}/Pasta.2.jpg"), b"").unwrap();
        fs::write(format!("{temp_path}/Pasta.1.2.jpg"), b"").unwrap();

        let recipe = recipe_from_path(path).unwrap();
        assert_eq!(
            recipe.get_step_image(0, 2),
            Some(Utf8Path::new(temp_path).join("Pasta.2.jpg").to_string())
        );
        assert_eq!(
            recipe.get_step_image(1, 2),
            Some(Utf8Path::new(temp_path).join("Pasta.1.2.jpg").to_string())
        );
        let sections: Vec<u32> = recipe
            .step_images()
            .images
            .iter()
            .map(|i| i.section)
            .collect();
        assert_eq!(sections, vec![0, 1]);
    }
}
