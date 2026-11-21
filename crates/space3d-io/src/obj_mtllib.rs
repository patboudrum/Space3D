//! The `.mtl` libraries an OBJ file names (`mtllib`), read safely.

use std::path::{Component, Path};

use crate::mtl::{self, Defined};

/// Largest `.mtl` read (a hostile file cannot exhaust memory).
const MAX_MTL_BYTES: u64 = 16 * 1024 * 1024;
/// Most `mtllib` lines honoured in one file.
pub(crate) const MAX_LIBRARIES: usize = 8;

/// Reads `.mtl` files named by an `mtllib` line into `defs`. A name must be a relative path that
/// stays inside the OBJ's folder (a hostile file cannot make us open anything else), and what is
/// not found or not a regular file is skipped: the objects just arrive without that material.
pub(crate) fn read_libraries(obj: &Path, rest: &str, defs: &mut Defined, loads: &mut usize) {
    let whole = rest.trim();
    // A name may hold spaces; failing that the line is a list of names.
    let mut candidates = vec![whole];
    candidates.extend(whole.split_whitespace().filter(|_| whole.contains(' ')));
    let dir = obj.parent().unwrap_or(Path::new(""));
    for name in candidates {
        let relative = Path::new(name);
        let safe = !name.is_empty()
            && relative
                .components()
                .all(|c| matches!(c, Component::Normal(_)));
        if !safe || *loads >= MAX_LIBRARIES {
            continue;
        }
        let file = dir.join(relative);
        let regular =
            std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= MAX_MTL_BYTES);
        if !regular {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&file) {
            *loads += 1;
            mtl::parse(
                &String::from_utf8_lossy(&bytes),
                file.parent().unwrap_or(dir),
                defs,
            );
            if name == whole {
                return;
            }
        }
    }
}
