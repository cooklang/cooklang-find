# Platform Bindings

cooklang-find provides native bindings for iOS (Swift) and Android (Kotlin) through [UniFFI](https://mozilla.github.io/uniffi-rs/).

## Building Bindings

### Prerequisites

- Rust toolchain (install via [rustup](https://rustup.rs/))
- For iOS: macOS with Xcode
- For Android: Android NDK

### Quick Start

Generate bindings only (no cross-compilation):

```bash
# Swift bindings
./scripts/build-swift.sh --generate-only

# Kotlin bindings
./scripts/build-kotlin.sh --generate-only
```

Build for all platforms:

```bash
# Swift (requires macOS)
./scripts/build-swift.sh --all

# Kotlin/Android (requires Android NDK)
ANDROID_NDK_HOME=/path/to/ndk ./scripts/build-kotlin.sh --all
```

## Swift / iOS

### Installation

#### Swift Package Manager

Add to your `Package.swift`:

```swift
dependencies: [
    .package(url: "https://github.com/cooklang/cooklang-find", from: "0.5.1")
]
```

Or add via Xcode: File → Add Package Dependencies → Enter the repository URL.

#### Manual Installation

1. Download the latest release from GitHub
2. Drag `CooklangFind.xcframework` into your Xcode project
3. Add the Swift source files to your target

### Usage

```swift
import CooklangFind

// Load a recipe by name
do {
    let recipe = try getRecipe(baseDirs: ["./recipes"], name: "pancakes")
    print("Recipe: \(recipe.name() ?? "Unknown")")
    print("Servings: \(recipe.metadata().servings ?? 0)")

    // Get recipe content
    let content = try recipe.content()
    print(content)

    // Access step images
    let stepImages = recipe.stepImages()
    for image in stepImages.images {
        print("Section \(image.section), Step \(image.step): \(image.imagePath)")
    }
} catch let error as CooklangError {
    print("Error: \(error)")
}

// Search for recipes
let results = try search(baseDir: "./recipes", query: "chocolate")
for recipe in results {
    print("Found: \(recipe.name() ?? "Unknown")")
}

// Build a recipe tree
let tree = try buildTree(baseDir: "./recipes")
for node in tree.allNodes() {
    print("\(node.name) - hasRecipe: \(node.hasRecipe)")
}

// List one folder: only its own recipes are read, subfolders are just counted
let listing = try listDir(dir: "./recipes")
for entry in listing.entries {
    switch entry {
    case .recipe(let recipe): print("Recipe: \(recipe.name() ?? "Unknown")")
    case .folder(let name, _, let recipeCount, let pictures):
        print("Folder: \(name) (\(recipeCount)), picture: \(pictures.first ?? "none")")
    }
}

// Create recipe from content
let content = """
---
title: Quick Omelette
servings: 2
---

Crack @eggs{3} into a bowl and whisk.
"""
let recipe = try recipeFromContent(content: content, name: nil)
print(recipe.name()) // "Quick Omelette"
```

### Error Handling

All functions that can fail throw `CooklangError`:

```swift
do {
    let recipe = try getRecipe(baseDirs: ["./recipes"], name: "nonexistent")
} catch let error as CooklangError.NotFound {
    print("Recipe not found: \(error.message)")
} catch let error as CooklangError.IoError {
    print("IO error: \(error.message)")
} catch {
    print("Other error: \(error)")
}
```

## Kotlin / Android

### Installation

#### Gradle (GitHub Packages)

Add to your `settings.gradle.kts`:

```kotlin
dependencyResolutionManagement {
    repositories {
        maven {
            url = uri("https://maven.pkg.github.com/cooklang/cooklang-find")
            credentials {
                username = System.getenv("GITHUB_ACTOR") ?: project.findProperty("gpr.user") as String?
                password = System.getenv("GITHUB_TOKEN") ?: project.findProperty("gpr.token") as String?
            }
        }
    }
}
```

Add to your `build.gradle.kts`:

```kotlin
dependencies {
    implementation("org.cooklang:cooklang-find:0.5.1")
}
```

#### Manual Installation

1. Download the latest `cooklang-find-android.zip` from GitHub releases
2. Extract and copy the `cooklang-find-android` module to your project
3. Add to your `settings.gradle.kts`:

```kotlin
include(":cooklang-find-android")
```

4. Add to your app's `build.gradle.kts`:

```kotlin
dependencies {
    implementation(project(":cooklang-find-android"))
}
```

### Usage

```kotlin
import org.cooklang.find.*

// Load a recipe by name
try {
    val recipe = getRecipe(listOf("./recipes"), "pancakes")
    println("Recipe: ${recipe.name()}")
    println("Servings: ${recipe.metadata().servings}")

    // Get recipe content
    val content = recipe.content()
    println(content)

    // Access step images
    val stepImages = recipe.stepImages()
    stepImages.images.forEach { image ->
        println("Section ${image.section}, Step ${image.step}: ${image.imagePath}")
    }
} catch (e: CooklangError) {
    println("Error: ${e.message}")
}

// Search for recipes
val results = search("./recipes", "chocolate")
results.forEach { recipe ->
    println("Found: ${recipe.name()}")
}

// Build a recipe tree
val tree = buildTree("./recipes")
tree.allNodes().forEach { node ->
    println("${node.name} - hasRecipe: ${node.hasRecipe}")
}

// List one folder: only its own recipes are read, subfolders are just counted
val listing = listDir("./recipes")
listing.entries.forEach { entry ->
    when (entry) {
        is FfiDirEntry.Recipe -> println("Recipe: ${entry.recipe.name()}")
        is FfiDirEntry.Folder -> println("Folder: ${entry.name} (${entry.recipeCount}), picture: ${entry.pictures.firstOrNull()}")
    }
}

// Create recipe from content
val content = """
---
title: Quick Omelette
servings: 2
---

Crack @eggs{3} into a bowl and whisk.
""".trimIndent()

val recipe = recipeFromContent(content, null)
println(recipe.name()) // "Quick Omelette"
```

### Error Handling

All functions that can fail throw `CooklangError`:

```kotlin
try {
    val recipe = getRecipe(listOf("./recipes"), "nonexistent")
} catch (e: CooklangError.NotFound) {
    println("Recipe not found: ${e.message}")
} catch (e: CooklangError.IoError) {
    println("IO error: ${e.message}")
} catch (e: CooklangError) {
    println("Other error: ${e.message}")
}
```

### ProGuard Rules

If you use ProGuard/R8, the AAR includes consumer rules. If needed manually:

```proguard
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class org.cooklang.find.** { *; }
```

## API Reference

### Upgrading from 0.10

- `relatedFiles()` is now `relatedFiles(baseDir)`: references resolve against the collection root you pass, not the recipe's own folder, and a reference that leaves the root is not followed.
- Step images: a sectioned image's `section` is now its real one-based section. `Name.1.2.jpg` reports `section: 1` (it used to collapse into section 0 and collide with `Name.2.jpg`). `getStepImage(0, n)` reads only `Name.n.ext`.
- Image extensions match in any letter case, and `heic` is recognised.
- `parseMenu` no longer loads a referenced recipe from outside the base dirs (`@../x` is treated as missing) and now resolves `@./Name.cook` and `@./Name.COOK`.
- `relatedFiles` ignores references inside frontmatter and comments, follows `.menu` references, and lists each file once.
- Image file stems must match the recipe's stem exactly; `pasta.jpg` is no longer the title image of `Pasta.cook` on a case-insensitive filesystem. `Name.01.jpg` (leading zero) is not a step image.
- `StepImageCollection` JSON: `images` (zero-based nested maps) is replaced by `linear` and `sectioned` (one-based keys).

### Functions

| Function | Description |
|----------|-------------|
| `getRecipe(baseDirs, name)` | Load a recipe by name from directories |
| `recipeFromContent(content, name)` | Create a recipe from string content |
| `recipeFromPath(path)` | Create a recipe from a file path |
| `search(baseDir, query)` | Search for recipes matching a query |
| `searchWithMetadataFilter(baseDir, query, filterJson)` | Search matching a query, keeping only recipes whose frontmatter satisfies a metadata filter (JSON grammar; empty `query` is a pure, frontmatter-only filter) |
| `buildTree(baseDir)` | Build a hierarchical tree of recipes (reads every recipe in the subtree) |
| `listDir(dir)` | List one folder without opening any file: its recipes (each reads its frontmatter on the first `name()`, `metadata()`, `titleImage()` or `tags()` call; `path()`, `fileName()`, `isMenu()` never do) and subfolders (with recursive recipe counts and folder pictures), plus the listed folder's own pictures |
| `folderPictures(dir)` | A folder's own pictures, best first: files directly inside it named `folder` with jpg/jpeg/png/webp/heic (that order), name and extension in any ASCII case (`Folder.JPG` counts), paths in the file's own spelling. Hidden files, directories and `folder.1.jpg` never count. Take the first one the app can draw. Opens no file; `listDir` gives the same per subfolder without another read |
| `countRecipes(dir)` | Count recipes under a folder by file name, without opening them |
| `listMenusForDate(baseDirs, date)` | Find `.menu` files with a section header containing `date` |
| `listMenusBetween(baseDirs, from, to)` | Find `.menu` files with a section dated in `from`...`to` (inclusive, `YYYY-MM-DD`), in one walk; returns each path with its parsed menu (scales not resolved) |
| `parseMenu(path, baseDirs, scale)` | Parse a `.menu` file into days, meals, and items, resolving recipe reference scales. References resolve with `resolveReference` against each of `baseDirs` in turn, not the menu's folder; `{=2}` is still multiplied by `scale`; missing recipes fall back silently to the raw quantity. Throws `MenuError` if `path` is not a `.menu` file, or if `scale` is not finite or is `<= 0` |
| `parseMenuContent(content, name)` | Parse menu text without resolving scales |
| `companionFiles(recipePath)` | The images that belong to a recipe (`Name.ext`, `Name.N.ext`, `Name.S.N.ext`; jpg/jpeg/png/webp/heic in any case), title first, then `Name.N.ext` by step, then `Name.S.N.ext` by section and step; every extension variant of a slot is included. Opens no file |
| `renamedCompanions(from, to)` | For each companion of `from`, its path once the recipe is at `to` (old stem swapped for the new, in `to`'s folder). A companion that would not move is not listed, so the list is empty when `from == to`. The caller moves the files |
| `resolveReference(baseDir, reference)` | The file a `@./path` reference means, resolved against the collection root: a `.cook`/`.menu` suffix as written first, then `.cook`, then `.menu`, extension in any case; nothing when missing or outside the root |
| `libraryVersion()` | Get the library version string |

### Types

#### FfiRecipeEntry

| Method | Returns | Description |
|--------|---------|-------------|
| `name()` | `String?` | Recipe name (from title or filename) |
| `path()` | `String?` | File path (if file-backed) |
| `fileName()` | `String?` | File name (if file-backed) |
| `content()` | `String` | Full recipe content |
| `metadata()` | `FfiMetadata` | Recipe metadata |
| `tags()` | `List<String>` | Recipe tags |
| `titleImage()` | `String?` | Title image path/URL |
| `stepImages()` | `FfiStepImages` | Step images |
| `isMenu()` | `Boolean` | Whether this is a .menu file |
| `getStepImage(section, step)` | `String?` | Get specific step image (`section` 0 for a recipe without sections; steps one-based) |
| `companionFiles()` | `List<String>` | Title and step images next to this recipe; every extension variant of a slot is included |
| `relatedFiles(baseDir)` | `List<String>` | Companions plus referenced recipes and menus, recursively; references resolve against `baseDir` |
| `getMetadataValue(key)` | `String?` | Get metadata value as JSON |

#### FfiMetadata

| Field | Type | Description |
|-------|------|-------------|
| `title` | `String?` | Recipe title |
| `servings` | `Long?` | Number of servings |
| `tags` | `List<String>` | Recipe tags |
| `imageUrl` | `String?` | Primary image URL |
| `rawJson` | `String` | Full metadata as JSON |

#### FfiStepImages

| Field | Type | Description |
|-------|------|-------------|
| `images` | `List<StepImageEntry>` | All step images |
| `count` | `UInt` | Total image count |

#### StepImageEntry

| Field | Type | Description |
|-------|------|-------------|
| `section` | `UInt` | Section number (0 = no sections; otherwise the one-based section) |
| `step` | `UInt` | Step number (1-indexed) |
| `imagePath` | `String` | Path to image |

#### FfiRenamedFile

| Field | Type | Description |
|-------|------|-------------|
| `from` | `String` | The companion's current path |
| `to` | `String` | Its path after the rename |

#### FfiRecipeTree

| Method | Returns | Description |
|--------|---------|-------------|
| `root()` | `FfiTreeNode` | Root node |
| `allNodes()` | `List<FfiTreeNode>` | All nodes flattened |
| `allRecipes()` | `List<FfiRecipeEntry>` | All recipes |
| `getChild(name)` | `FfiTreeNode?` | Get child by name |
| `recipe()` | `FfiRecipeEntry?` | Recipe at root |
| `getRecipeAtPath(path)` | `FfiRecipeEntry?` | Get recipe by path |

#### FfiTreeNode

| Field | Type | Description |
|-------|------|-------------|
| `name` | `String` | Node name |
| `path` | `String` | Full path |
| `hasRecipe` | `Boolean` | Whether node has a recipe |
| `children` | `List<String>` | Child node names |
| `recipeCount` | `UInt` | Recipes in this subtree, including nested ones |

#### FfiDirListing

| Field | Type | Description |
|-------|------|-------------|
| `path` | `String` | The listed directory |
| `entries` | `List<FfiDirEntry>` | Its children, sorted by file name |
| `pictures` | `List<String>` | The listed folder's own pictures, best first (see `folderPictures`); at the top of a collection, the collection's picture |

#### FfiDirEntry

| Variant | Fields | Description |
|---------|--------|-------------|
| `Recipe` | `recipe: FfiRecipeEntry` | A .cook/.menu file directly in the folder, read lazily; listed even if its content can't be read (empty metadata) |
| `Folder` | `name: String`, `path: String`, `recipeCount: UInt`, `pictures: List<String>` | A subfolder; `recipeCount` includes nested recipes and files not downloaded yet; `pictures` are its own folder pictures, best first (see `folderPictures`), from the same read |

#### FfiMenuMatch

| Field | Type | Description |
|-------|------|-------------|
| `path` | `String` | Path of the `.menu` file |
| `menu` | `FfiMenu` | Its parsed menu; scales are not resolved |

#### FfiMenu

| Field | Type | Description |
|-------|------|-------------|
| `name` | `String` | Frontmatter title, else the file name |
| `metadata` | `FfiMetadata` | Menu frontmatter |
| `sections` | `List<FfiMenuSection>` | Sections (usually days) in file order |
| `dates` | `List<String>` | Distinct section dates in file order |
| `firstDate` / `lastDate` | `String?` | Earliest / latest section date |
| `recipeReferences` | `List<FfiMenuItem>` | Recipe references, deduplicated by path; each keeps its first occurrence's quantity and scale. Iterate `sections` for per-occurrence scales (e.g. shopping lists) |

#### FfiMenuSection

| Field | Type | Description |
|-------|------|-------------|
| `name` | `String?` | Header text, e.g. `Saturday (2026-03-07)`; null before the first header |
| `date` | `String?` | First `YYYY-MM-DD` in the header |
| `meals` | `List<FfiMenuMeal>` | Meals in file order |

#### FfiMenuMeal

| Field | Type | Description |
|-------|------|-------------|
| `mealType` | `String?` | e.g. `Breakfast`; null for items before the first meal heading |
| `time` | `String?` | Time as written, `H:MM` or `HH:MM`, from a heading like `Breakfast (08:30):` |
| `items` | `List<FfiMenuItem>` | Items in file order |

#### FfiMenuItem

| Variant | Fields | Description |
|---------|--------|-------------|
| `RecipeReference` | `name`, `path`, `quantity?`, `unit?`, `scale: Double?`, `optional: Bool` | `@./Folder/Recipe{2}`; `path` is relative to the library root, with `./` and `.cook` stripped (a `.menu` suffix is kept); to load it, pass `path` to `resolveReference(baseDir, path)`; do not append `.cook` by hand or pass it to `getRecipe`, which mis-detects an extension in dotted names such as "Mr. Smith's Stew"; `scale` is set by `parseMenu`; `optional` is true for `@?./Recipe{}` |
| `Ingredient` | `name`, `quantity?`, `unit?` | A loose ingredient; quantity as written |
| `Text` | `text` | Connecting text such as ` with ` |
| `Note` | `text` | A `-- comment`, or a `> note` line (consecutive ones make one note) |
| `LineBreak` | — | Separates items written on different lines of the same meal; never first or last |

## CI/CD

The GitHub Actions workflow automatically:

1. Tests the Rust library on push/PR
2. Builds Swift XCFramework (arm64 device + arm64/x86_64 simulator)
3. Builds Android AAR with native libraries (arm64-v8a, armeabi-v7a, x86_64)
4. Creates GitHub Release with all artifacts
5. Updates `Package.swift` with correct checksum for SPM
6. Publishes Android AAR to GitHub Packages Maven repository

To create a release:

```bash
git tag v0.5.2
git push origin v0.5.2
```

This will trigger the workflow to build and publish:
- `CooklangFindFFI.xcframework.zip` - XCFramework binary (used by Package.swift)
- `CooklangFind-ios.zip` - Full iOS package with Swift sources
- `cooklang-find-android.zip` - Android library module with JNI libs
- Android AAR published to `maven.pkg.github.com/cooklang/cooklang-find`
