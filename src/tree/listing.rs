//! Shallow, one-level directory listing.
//!
//! [`build_tree`](super::build_tree) opens and parses every recipe in a
//! subtree, which is too slow for a UI that only shows one folder at a time
//! (and, on iCloud, can trigger downloads of files nobody is looking at).
//! [`list_dir`] reads only the folder being shown, and opens no file: recipes
//! directly inside it read their frontmatter on first access, subfolders are
//! only counted, by file name. The same reads find each folder's own
//! picture ([`folder_pictures`]).
//! <https://github.com/cooklang/cooklang-find/issues/17>,
//! <https://github.com/cooklang/cooklang-find/issues/26>

use super::TreeError;
use crate::model::{RecipeEntry, IMAGE_EXTENSIONS};
use crate::walk::is_recipe_file;
use camino::{Utf8Path, Utf8PathBuf};
use std::fs;

/// The direct children of one directory.
#[derive(Debug)]
pub struct DirListing {
    /// The directory that was listed.
    pub path: Utf8PathBuf,
    /// Its recipes and subfolders, sorted by file name.
    pub entries: Vec<DirEntry>,
    /// The listed directory's own pictures, best first (see
    /// [`folder_pictures`]). At the top of a collection, this is the
    /// collection's picture.
    pub pictures: Vec<Utf8PathBuf>,
}

/// One child of a [`DirListing`].
#[derive(Debug)]
pub enum DirEntry {
    /// A `.cook`/`.menu` file directly in the listed directory, built with
    /// [`RecipeEntry::from_path_lazy`]: its frontmatter is read on first
    /// access, not by [`list_dir`].
    Recipe(RecipeEntry),
    /// A subdirectory. It is counted, never parsed.
    Folder {
        /// Directory name.
        name: String,
        /// Full path to the directory.
        path: Utf8PathBuf,
        /// Recipes in this folder, however deeply nested.
        recipe_count: usize,
        /// The folder's own pictures (`folder.jpg` and the like, directly
        /// inside it), best first; empty when it has none. See
        /// [`folder_pictures`].
        pictures: Vec<Utf8PathBuf>,
    },
}

/// Lists the recipes and subfolders directly inside `dir`.
///
/// No file is opened. Recipes at this level are listed by name as
/// [`RecipeEntry::from_path_lazy`] entries: their frontmatter is read the first
/// time a caller asks for it (`metadata()`, `name()`, `title_image()`,
/// `tags()`), so only the rows that are shown cost a file read. A recipe whose
/// content can't be read is still listed, so the recipe entries at a level
/// always match that level's by-name count. Each subfolder gets a recursive
/// [`count_recipes`], which looks at file names only, and its
/// [`folder_pictures`], taken from the same read of the subfolder. Folders
/// without any recipe are listed too, with a count of `0`, so a folder
/// picker can offer them.
///
/// Hidden files and directories (name starting with `.`) are skipped, as
/// they are by `build_tree`.
///
/// # Examples
///
/// ```no_run
/// use cooklang_find::tree::{list_dir, DirEntry};
///
/// let listing = list_dir("./recipes")?;
/// for entry in &listing.entries {
///     match entry {
///         DirEntry::Recipe(recipe) => println!("{:?}", recipe.name()),
///         DirEntry::Folder { name, recipe_count, .. } => {
///             println!("{name}/ ({recipe_count})")
///         }
///     }
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn list_dir<P: AsRef<Utf8Path>>(dir: P) -> Result<DirListing, TreeError> {
    let dir = dir.as_ref();
    check_dir(dir)?;

    let mut children = visible_children(dir)?;
    children.sort();
    let pictures = pictures_among(&children);

    let mut entries = Vec::new();
    for path in children {
        if path.is_dir() {
            // One read of the subfolder serves both its count and its picture.
            let (recipe_count, pictures) = match visible_children(&path) {
                Ok(inside) => (count_among(&inside), pictures_among(&inside)),
                Err(_) => (0, Vec::new()),
            };
            entries.push(DirEntry::Folder {
                name: path.file_name().unwrap_or_default().to_string(),
                path,
                recipe_count,
                pictures,
            });
        } else if is_recipe_file(&path) {
            entries.push(DirEntry::Recipe(RecipeEntry::from_path_lazy(path)));
        }
    }

    Ok(DirListing {
        path: dir.to_path_buf(),
        entries,
        pictures,
    })
}

/// A folder's own pictures, best first: the files directly inside `dir`
/// named `folder` with one of [`IMAGE_EXTENSIONS`] (`folder.jpg`,
/// `folder.png`, ...), as in the Cooklang conventions' "Folder pictures".
///
/// - The name and the extension match in any ASCII case, so `Folder.JPG`
///   counts. Paths keep the file's own spelling, so they also work on
///   case-sensitive file systems.
/// - The order is that of [`IMAGE_EXTENSIONS`]: `jpg`, `jpeg`, `png`,
///   `webp`, `heic`. The first is the folder's picture; an application that
///   can't draw it takes the next one.
/// - Hidden files (`.folder.jpg`), directories, and step images of a recipe
///   called `folder` (`folder.1.jpg`) never count. Next to `folder.cook`,
///   `folder.jpg` is both that recipe's title image and the folder's
///   picture.
///
/// Opens no file. Empty when `dir` has no picture or can't be read.
/// [`list_dir`] gives the same pictures for the listed folder and each
/// subfolder, without reading any folder twice.
///
/// ```no_run
/// use cooklang_find::folder_pictures;
///
/// if let Some(picture) = folder_pictures("./recipes/Desserts").first() {
///     println!("Desserts: {picture}");
/// }
/// ```
pub fn folder_pictures<P: AsRef<Utf8Path>>(dir: P) -> Vec<Utf8PathBuf> {
    visible_children(dir.as_ref()).map_or_else(|_| Vec::new(), |inside| pictures_among(&inside))
}

/// Counts the `.cook`/`.menu` files under `dir`, however deeply nested.
///
/// Files are matched by name and never opened, so this is cheap and counts
/// files whose content isn't available locally (iCloud placeholders) too.
/// Hidden files and directories are skipped, as by
/// [`build_tree`](super::build_tree). Subdirectories that can't be read
/// contribute nothing rather than failing the count.
pub fn count_recipes<P: AsRef<Utf8Path>>(dir: P) -> Result<usize, TreeError> {
    let dir = dir.as_ref();
    check_dir(dir)?;
    Ok(count_in(dir))
}

fn check_dir(dir: &Utf8Path) -> Result<(), TreeError> {
    if !dir.exists() {
        return Err(TreeError::DirectoryNotFound(dir.to_string()));
    }
    if !dir.is_dir() {
        return Err(TreeError::NotADirectory(dir.to_string()));
    }
    Ok(())
}

fn count_in(dir: &Utf8Path) -> usize {
    visible_children(dir).map_or(0, |children| count_among(&children))
}

/// Recipes among the entries of one directory, however deeply nested.
fn count_among(children: &[Utf8PathBuf]) -> usize {
    children
        .iter()
        .map(|path| {
            if path.is_dir() {
                count_in(path)
            } else {
                usize::from(is_recipe_file(path))
            }
        })
        .sum()
}

/// The folder pictures among the entries of one directory, best first, then
/// by file name.
fn pictures_among(children: &[Utf8PathBuf]) -> Vec<Utf8PathBuf> {
    let mut found: Vec<(usize, &Utf8PathBuf)> = children
        .iter()
        .filter_map(|path| Some((picture_rank(path.file_name()?)?, path)))
        .filter(|(_, path)| path.is_file())
        .collect();
    found.sort();
    found.into_iter().map(|(_, path)| path.clone()).collect()
}

/// `folder.jpg` → 0 through `folder.heic` → 4, in any ASCII case; `None`
/// for any other name, including `folder.1.jpg` and `.folder.jpg`.
fn picture_rank(file_name: &str) -> Option<usize> {
    let (stem, ext) = file_name.split_once('.')?;
    if !stem.eq_ignore_ascii_case("folder") {
        return None;
    }
    IMAGE_EXTENSIONS
        .iter()
        .position(|e| e.eq_ignore_ascii_case(ext))
}

/// Paths of the entries of `dir`, without hidden ones and without names that
/// aren't valid UTF-8 (which `build_tree` can't represent either).
fn visible_children(dir: &Utf8Path) -> Result<Vec<Utf8PathBuf>, TreeError> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let Ok(path) = Utf8PathBuf::from_path_buf(entry?.path()) else {
            continue;
        };
        if path.file_name().is_some_and(|n| !n.starts_with('.')) {
            paths.push(path);
        }
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_tree;
    use indoc::indoc;
    use tempfile::TempDir;

    fn temp_dir() -> (TempDir, Utf8PathBuf) {
        let temp_dir = TempDir::new().unwrap();
        let path = Utf8PathBuf::from_path_buf(temp_dir.path().to_path_buf()).unwrap();
        (temp_dir, path)
    }

    fn create_recipe(dir: &Utf8Path, file_name: &str, content: &str) -> Utf8PathBuf {
        fs::create_dir_all(dir).unwrap();
        let path = dir.join(file_name);
        fs::write(&path, content).unwrap();
        path
    }

    fn folder<'a>(listing: &'a DirListing, wanted: &str) -> (&'a Utf8PathBuf, usize) {
        listing
            .entries
            .iter()
            .find_map(|e| match e {
                DirEntry::Folder {
                    name,
                    path,
                    recipe_count,
                    ..
                } if name == wanted => Some((path, *recipe_count)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no folder {wanted}"))
    }

    fn recipe_names(listing: &DirListing) -> Vec<String> {
        listing
            .entries
            .iter()
            .filter_map(|e| match e {
                DirEntry::Recipe(r) => r.name().clone(),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn lists_recipes_and_folders_one_level_deep() {
        let (_tmp, root) = temp_dir();
        create_recipe(
            &root,
            "pancakes.cook",
            indoc! {r#"
                ---
                title: Fluffy Pancakes
                ---

                Make pancakes"#},
        );
        create_recipe(&root, "week.menu", "Monday: @./pancakes{}");
        create_recipe(&root.join("dessert"), "cake.cook", "Bake cake");
        fs::write(root.join("notes.txt"), "not a recipe").unwrap();
        fs::write(root.join("pancakes.jpg"), "image").unwrap();

        let listing = list_dir(&root).unwrap();

        assert_eq!(listing.path, root);
        assert_eq!(listing.entries.len(), 3);
        assert_eq!(recipe_names(&listing), vec!["Fluffy Pancakes", "week"]);
        let (path, count) = folder(&listing, "dessert");
        assert_eq!(path, &root.join("dessert"));
        assert_eq!(count, 1);
    }

    #[test]
    fn recipe_entries_carry_title_image() {
        let (_tmp, root) = temp_dir();
        create_recipe(&root, "pancakes.cook", "Make pancakes");
        fs::write(root.join("pancakes.jpg"), "image").unwrap();

        let listing = list_dir(&root).unwrap();

        let DirEntry::Recipe(recipe) = &listing.entries[0] else {
            panic!("expected a recipe");
        };
        assert!(recipe.title_image().is_some());
    }

    #[test]
    fn folder_counts_are_recursive_and_match_build_tree() {
        let (_tmp, root) = temp_dir();
        let bakery = root.join("bakery");
        create_recipe(&bakery, "pita.cook", "Bake pita");
        create_recipe(&bakery.join("breads"), "sourdough.cook", "Bake sourdough");
        create_recipe(&bakery.join("breads"), "focaccia.cook", "Bake focaccia");
        create_recipe(&bakery.join("breads/old"), "rye.menu", "Bake rye");

        let listing = list_dir(&root).unwrap();
        let tree = build_tree(&root).unwrap();

        let (_, count) = folder(&listing, "bakery");
        assert_eq!(count, 4);
        assert_eq!(count, tree.children["bakery"].recipe_count());

        let nested = list_dir(&bakery).unwrap();
        let (_, breads) = folder(&nested, "breads");
        assert_eq!(
            breads,
            tree.children["bakery"].children["breads"].recipe_count()
        );
        assert_eq!(count_recipes(&root).unwrap(), tree.recipe_count());
    }

    #[test]
    fn folder_holding_only_subfolders() {
        let (_tmp, root) = temp_dir();
        let household = root.join("household");
        create_recipe(&household.join("laundry"), "detergent.cook", "Mix");
        create_recipe(&household.join("floors"), "cleaner.cook", "Mix");
        create_recipe(&household.join("floors"), "polish.cook", "Mix");

        let listing = list_dir(&household).unwrap();

        assert!(recipe_names(&listing).is_empty());
        assert_eq!(folder(&listing, "floors").1, 2);
        assert_eq!(folder(&listing, "laundry").1, 1);
        assert_eq!(folder(&list_dir(&root).unwrap(), "household").1, 3);
    }

    #[test]
    fn empty_folders_are_listed_with_zero_count() {
        let (_tmp, root) = temp_dir();
        fs::create_dir_all(root.join("empty/nested")).unwrap();

        let listing = list_dir(&root).unwrap();

        assert_eq!(folder(&listing, "empty").1, 0);
    }

    #[test]
    fn skips_hidden_files_and_directories() {
        let (_tmp, root) = temp_dir();
        create_recipe(&root, "pancakes.cook", "Make pancakes");
        fs::write(root.join("._pancakes.cook"), b"\x00\x05\x16\x07").unwrap();
        create_recipe(&root.join(".Trashes"), "deleted.cook", "Gone");
        create_recipe(&root.join("dessert"), "cake.cook", "Bake cake");
        fs::write(root.join("dessert/._cake.cook"), b"\x00\x05\x16\x07").unwrap();
        create_recipe(&root.join("dessert/.git"), "stale.cook", "Old");

        let listing = list_dir(&root).unwrap();

        assert_eq!(listing.entries.len(), 2);
        assert_eq!(recipe_names(&listing), vec!["pancakes"]);
        assert_eq!(folder(&listing, "dessert").1, 1);
        assert_eq!(
            count_recipes(&root).unwrap(),
            build_tree(&root).unwrap().recipe_count()
        );
    }

    #[cfg(unix)]
    #[test]
    fn counts_files_whose_content_cannot_be_read() {
        use std::os::unix::fs::PermissionsExt;

        let (_tmp, root) = temp_dir();
        let dessert = root.join("dessert");
        create_recipe(&dessert, "cake.cook", "Bake cake");
        let locked = create_recipe(&dessert, "pie.cook", "Bake pie");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(&locked).is_ok() {
            return; // Running as root: permissions don't stop the read.
        }

        // Neither file is opened to be counted.
        assert_eq!(folder(&list_dir(&root).unwrap(), "dessert").1, 2);
        // At the listed level, the unreadable recipe is listed too (falling
        // back to its file stem), so rows match the parent's count.
        assert_eq!(
            recipe_names(&list_dir(&dessert).unwrap()),
            vec!["cake", "pie"]
        );
    }

    #[test]
    fn recipe_entries_are_read_on_first_access() {
        let (_tmp, root) = temp_dir();
        let path = create_recipe(&root, "pancakes.cook", "---\ntitle: Listed\n---\n");

        let listing = list_dir(&root).unwrap();
        // Changed after listing: an entry that read the file while listing
        // would still say "Listed".
        fs::write(&path, "---\ntitle: Read later\n---\n").unwrap();

        assert_eq!(recipe_names(&listing), vec!["Read later"]);
    }

    #[test]
    fn reports_missing_and_non_directory_paths() {
        let (_tmp, root) = temp_dir();
        let file = create_recipe(&root, "pancakes.cook", "Make pancakes");

        assert!(matches!(
            list_dir(root.join("missing")),
            Err(TreeError::DirectoryNotFound(_))
        ));
        assert!(matches!(list_dir(&file), Err(TreeError::NotADirectory(_))));
        assert!(matches!(
            count_recipes(&file),
            Err(TreeError::NotADirectory(_))
        ));
    }

    #[test]
    fn lists_and_counts_non_lowercase_extensions() {
        // https://github.com/cooklang/cooklang-find/issues/11
        let (_tmp, root) = temp_dir();
        create_recipe(&root, "pie.COOK", "Bake pie");
        create_recipe(&root, "week.Menu", "= Day 1");
        create_recipe(&root.join("dessert"), "cake.Cook", "Bake cake");

        let listing = list_dir(&root).unwrap();

        assert_eq!(recipe_names(&listing), vec!["pie", "week"]);
        assert_eq!(folder(&listing, "dessert").1, 1);
        assert_eq!(count_recipes(&root).unwrap(), 3);
    }

    /// File names of the named folder's pictures in `listing`.
    fn pictures_of(listing: &DirListing, wanted: &str) -> Vec<String> {
        listing
            .entries
            .iter()
            .find_map(|e| match e {
                DirEntry::Folder { name, pictures, .. } if name == wanted => Some(names(pictures)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no folder {wanted}"))
    }

    fn names(paths: &[Utf8PathBuf]) -> Vec<String> {
        paths
            .iter()
            .map(|p| p.file_name().unwrap().to_string())
            .collect()
    }

    // Case tests never create two names that differ only in case: macOS and
    // Windows file systems would treat them as one file.

    #[test]
    fn folder_picture_is_found_next_to_the_recipes() {
        let (_tmp, root) = temp_dir();
        let desserts = root.join("Desserts");
        create_recipe(&desserts, "Crêpes.cook", "Make crêpes");
        fs::write(desserts.join("Crêpes.jpg"), "image").unwrap();
        fs::write(desserts.join("folder.jpg"), "image").unwrap();
        fs::create_dir_all(root.join("Mains")).unwrap();

        let listing = list_dir(&root).unwrap();

        assert_eq!(pictures_of(&listing, "Desserts"), vec!["folder.jpg"]);
        assert!(pictures_of(&listing, "Mains").is_empty());
        // A folder picture is not a recipe and changes nothing else.
        assert_eq!(folder(&listing, "Desserts").1, 1);
        assert_eq!(recipe_names(&list_dir(&desserts).unwrap()), vec!["Crêpes"]);
    }

    #[test]
    fn folder_picture_name_matches_in_any_case() {
        let (_tmp, root) = temp_dir();
        fs::create_dir_all(root.join("Drinks")).unwrap();
        fs::write(root.join("Drinks/Folder.JPG"), "image").unwrap();

        let listing = list_dir(&root).unwrap();

        // Returned with its own spelling.
        assert_eq!(pictures_of(&listing, "Drinks"), vec!["Folder.JPG"]);
        assert_eq!(
            folder_pictures(root.join("Drinks")),
            vec![root.join("Drinks/Folder.JPG")]
        );
    }

    #[test]
    fn folder_pictures_come_in_extension_order_whatever_the_case() {
        let (_tmp, root) = temp_dir();
        let dir = root.join("Mixed");
        fs::create_dir_all(&dir).unwrap();
        for name in ["folder.heic", "FOLDER.PNG", "folder.webp", "Folder.jpeg"] {
            fs::write(dir.join(name), "image").unwrap();
        }

        assert_eq!(
            names(&folder_pictures(&dir)),
            vec!["Folder.jpeg", "FOLDER.PNG", "folder.webp", "folder.heic"]
        );

        fs::write(dir.join("folder.jpg"), "image").unwrap();
        assert_eq!(names(&folder_pictures(&dir))[0], "folder.jpg");
    }

    #[test]
    fn only_folder_with_a_picture_extension_counts() {
        let (_tmp, root) = temp_dir();
        let dir = root.join("Odd");
        fs::create_dir_all(dir.join("folder.png")).unwrap(); // a directory
        for name in [
            ".folder.jpg",
            "._folder.jpg",
            "folder.1.jpg",
            "folder.1.2.jpg",
            "folder.gif",
            "folder.jpg.bak",
            "folder",
            "myfolder.jpg",
            "folders.jpg",
            "cover.jpg",
        ] {
            fs::write(dir.join(name), "image").unwrap();
        }

        assert!(folder_pictures(&dir).is_empty());
        assert!(pictures_of(&list_dir(&root).unwrap(), "Odd").is_empty());
    }

    #[test]
    fn folder_jpg_next_to_folder_cook_serves_both() {
        let (_tmp, root) = temp_dir();
        let dir = root.join("Odd");
        let recipe = create_recipe(&dir, "folder.cook", "Make it");
        fs::write(dir.join("folder.jpg"), "image").unwrap();
        fs::write(dir.join("folder.1.jpg"), "image").unwrap();

        assert_eq!(
            pictures_of(&list_dir(&root).unwrap(), "Odd"),
            vec!["folder.jpg"]
        );
        let entry = RecipeEntry::from_path(recipe).unwrap();
        assert_eq!(
            entry.title_image().as_deref(),
            Some(dir.join("folder.jpg").as_str())
        );
    }

    #[test]
    fn a_picture_deeper_down_is_not_the_folders() {
        let (_tmp, root) = temp_dir();
        let cakes = root.join("Desserts/Cakes");
        create_recipe(&cakes, "Sponge.cook", "Bake");
        fs::write(cakes.join("folder.jpg"), "image").unwrap();

        let listing = list_dir(&root).unwrap();

        assert!(pictures_of(&listing, "Desserts").is_empty());
        assert_eq!(
            pictures_of(&list_dir(root.join("Desserts")).unwrap(), "Cakes"),
            vec!["folder.jpg"]
        );
    }

    #[test]
    fn listing_carries_the_listed_folders_own_picture() {
        let (_tmp, root) = temp_dir();
        create_recipe(&root, "Pancakes.cook", "Make pancakes");
        fs::write(root.join("folder.webp"), "image").unwrap();

        let listing = list_dir(&root).unwrap();

        assert_eq!(listing.pictures, vec![root.join("folder.webp")]);
        // Still not a listed entry.
        assert_eq!(listing.entries.len(), 1);
    }

    #[test]
    fn folder_pictures_of_a_missing_folder_is_empty() {
        let (_tmp, root) = temp_dir();
        assert!(folder_pictures(root.join("missing")).is_empty());
        let file = create_recipe(&root, "pancakes.cook", "Make pancakes");
        assert!(folder_pictures(&file).is_empty());
    }
}
