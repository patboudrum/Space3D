//! Wavefront material libraries (`.mtl`): the scene's [`Material`] as OBJ writes it.
//!
//! What travels: base colour (`Kd`), specular level (`Ks`, the mean of its channels), emission
//! (`Ke`, colour times strength), metallic (`Pm`), roughness (`Pr`, or the legacy `Ns` shininess
//! when `Pr` is absent) and clear coat (`Pc`, `Pcr`), plus the base colour picture (`map_Kd`: its
//! file name travels, see `obj_texture`). Other textures (`map_*`), `map_Kd` options such as
//! `-s` / `-o`, transparency and the illumination model are ignored.
//!
//! `Ke` keeps the *product* of colour and strength: an emission above 1 comes back as a colour
//! with a strength, which renders the same but is not the split that was written.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use space3d_core::{MAX_EMISSION_STRENGTH, MAX_MATERIAL_NAME, MAX_MATERIALS, Material};

/// What `usemtl` says for "no material".
pub(crate) const NO_MATERIAL: &str = "off";

/// A name that fits on one line and has no space (many readers stop at the first one).
pub(crate) fn token(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_whitespace() || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    if clean.is_empty() {
        "Material".to_owned()
    } else {
        clean
    }
}

/// One material of a library being written: its unique name, its values and the file of its
/// base colour picture (next to the library).
pub(crate) struct Entry<'a> {
    pub name: String,
    pub material: &'a Material,
    pub map: Option<String>,
}

/// The library text for `materials` (names already made unique and space-free).
pub(crate) fn write(materials: &[Entry]) -> String {
    let mut out = String::from("# Space3D\n");
    for Entry {
        name,
        material: m,
        map,
    } in materials
    {
        let _ = writeln!(out, "\nnewmtl {name}");
        let [r, g, b] = m.base_color;
        let _ = writeln!(out, "Kd {r} {g} {b}");
        let _ = writeln!(out, "Ks {0} {0} {0}", m.specular);
        let _ = writeln!(out, "Pm {}", m.metallic);
        let _ = writeln!(out, "Pr {}", m.roughness);
        // Legacy shininess, for readers that know nothing of `Pr`.
        let _ = writeln!(out, "Ns {}", (1.0 - m.roughness).powi(2) * 1000.0);
        if m.emission != [0.0; 3] {
            let [r, g, b] = m.emission.map(|c| c * m.emission_strength);
            let _ = writeln!(out, "Ke {r} {g} {b}");
        }
        if m.clearcoat > 0.0 {
            let _ = writeln!(out, "Pc {}", m.clearcoat);
            let _ = writeln!(out, "Pcr {}", m.clearcoat_roughness);
        }
        if let Some(file) = map {
            let _ = writeln!(out, "map_Kd {file}");
        }
        out.push_str("d 1\nillum 2\n");
    }
    out
}

/// A material being read, with the values that are only settled at its end.
struct Pending {
    material: Material,
    shininess: Option<f32>,
    roughness_given: bool,
    emission: Option<[f32; 3]>,
    /// The `map_Kd` file name, as written.
    base_map: Option<String>,
}

impl Pending {
    fn new(name: String) -> Self {
        Self {
            material: Material::new(name),
            shininess: None,
            roughness_given: false,
            emission: None,
            base_map: None,
        }
    }

    fn finish(mut self) -> (Material, Option<String>) {
        let m = &mut self.material;
        if !self.roughness_given
            && let Some(ns) = self.shininess
        {
            // The inverse of what `write` says (and of what Blender reads).
            m.roughness = 1.0 - (ns.clamp(0.0, 1000.0) / 1000.0).sqrt();
        }
        if let Some(ke) = self.emission {
            let peak = ke[0].max(ke[1]).max(ke[2]);
            if peak <= 1.0 {
                m.emission = ke;
                m.emission_strength = 1.0;
            } else {
                m.emission = ke.map(|c| c / peak);
                m.emission_strength = peak.min(MAX_EMISSION_STRENGTH);
            }
        }
        (self.material, self.base_map)
    }
}

/// The file a `map_Kd` line names: the options (`-s 1 1 1`, `-clamp on`, ...) are skipped, the
/// rest of the line is the name (it may hold spaces). `None` when no name is left.
fn map_file(rest: &str) -> Option<String> {
    // How many arguments each option takes (`-o` / `-s` / `-t` take up to three numbers).
    fn arguments(option: &str) -> (usize, bool) {
        match option {
            "-o" | "-s" | "-t" => (3, true),
            "-mm" => (2, false),
            _ => (1, false),
        }
    }
    let mut tokens = rest.split_whitespace().peekable();
    while let Some(&token) = tokens.peek() {
        if !token.starts_with('-') || token.len() < 2 {
            break;
        }
        tokens.next();
        let (count, numeric) = arguments(token);
        for _ in 0..count {
            let take = tokens
                .peek()
                .is_some_and(|t| !numeric || t.parse::<f32>().is_ok());
            if take {
                tokens.next();
            }
        }
    }
    let name = tokens.collect::<Vec<_>>().join(" ");
    (!name.is_empty()).then_some(name)
}

/// Every number of `rest`; `None` if one is not a finite number.
fn numbers(rest: &str) -> Option<Vec<f32>> {
    rest.split_whitespace()
        .map(|t| t.parse::<f32>().ok().filter(|v| v.is_finite()))
        .collect()
}

fn unit(rest: &str) -> Option<f32> {
    match numbers(rest)?[..] {
        [v, ..] => Some(v.clamp(0.0, 1.0)),
        [] => None,
    }
}

/// A colour: three numbers, or one for a grey. Clamped to `0..=1` unless `open` (emission).
fn colour(rest: &str, open: bool) -> Option<[f32; 3]> {
    let v = numbers(rest)?;
    let rgb = match v[..] {
        [g] => [g; 3],
        [r, g, b, ..] => [r, g, b],
        _ => return None,
    };
    Some(rgb.map(|c| if open { c.max(0.0) } else { c.clamp(0.0, 1.0) }))
}

/// A `map_Kd` file name and the folder of the library that said it (the name is relative to it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapRef {
    pub dir: PathBuf,
    pub file: String,
}

/// What the libraries define: the materials, and the `map_Kd` of those that have one.
#[derive(Default)]
pub(crate) struct Defined {
    pub materials: HashMap<String, Material>,
    pub base_maps: HashMap<String, MapRef>,
}

/// Reads a library. Unknown lines are ignored, bad numbers leave the default; a hostile file can
/// define at most [`MAX_MATERIALS`] materials. Later definitions of a name replace earlier ones.
pub(crate) fn parse(text: &str, dir: &Path, into: &mut Defined) {
    let mut current: Option<(String, Pending)> = None;
    let close = |current: &mut Option<(String, Pending)>, into: &mut Defined| {
        if let Some((name, pending)) = current.take() {
            let (material, map) = pending.finish();
            match map {
                Some(file) => into.base_maps.insert(
                    name.clone(),
                    MapRef {
                        dir: dir.to_path_buf(),
                        file,
                    },
                ),
                None => into.base_maps.remove(&name),
            };
            into.materials.insert(name, material);
        }
    };
    for line in text.lines() {
        let line = line.trim();
        let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        if key == "newmtl" {
            close(&mut current, into);
            if into.materials.len() >= MAX_MATERIALS {
                break;
            }
            let name: String = rest.chars().take(MAX_MATERIAL_NAME).collect();
            current = (!name.is_empty()).then(|| (name.clone(), Pending::new(name)));
            continue;
        }
        let Some((_, p)) = current.as_mut() else {
            continue;
        };
        let m = &mut p.material;
        match key {
            "Kd" => {
                if let Some(c) = colour(rest, false) {
                    m.base_color = c;
                }
            }
            "Ks" => {
                if let Some([r, g, b]) = colour(rest, false) {
                    m.specular = (r + g + b) / 3.0;
                }
            }
            "Ke" => p.emission = colour(rest, true).or(p.emission),
            "Pm" => m.metallic = unit(rest).unwrap_or(m.metallic),
            "Pr" => {
                if let Some(v) = unit(rest) {
                    m.roughness = v;
                    p.roughness_given = true;
                }
            }
            "Ns" => {
                p.shininess = numbers(rest)
                    .and_then(|v| v.first().copied())
                    .or(p.shininess)
            }
            "Pc" => m.clearcoat = unit(rest).unwrap_or(m.clearcoat),
            "map_Kd" => p.base_map = map_file(rest).or(p.base_map.take()),
            "Pcr" => m.clearcoat_roughness = unit(rest).unwrap_or(m.clearcoat_roughness),
            _ => {}
        }
    }
    close(&mut current, into);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> HashMap<String, Material> {
        let mut out = Defined::default();
        parse(text, Path::new(""), &mut out);
        out.materials
    }

    fn maps(text: &str) -> HashMap<String, String> {
        let mut out = Defined::default();
        parse(text, Path::new("d"), &mut out);
        out.base_maps
            .into_iter()
            .map(|(k, v)| (k, v.file))
            .collect()
    }

    #[test]
    fn a_map_name_skips_options_and_keeps_spaces() {
        let all = maps(
            "newmtl a\nmap_Kd wood.png\nnewmtl b\nmap_Kd -s 2 2 1 -o 0.5 0 -clamp on my skin.png\n\
             newmtl c\nmap_Kd -bm 1\nnewmtl d\nmap_Kd one.png\nmap_Kd\nnewmtl e\nmap_Kd x.png\nnewmtl e\n",
        );
        assert_eq!(all["a"], "wood.png");
        assert_eq!(all["b"], "my skin.png");
        assert!(!all.contains_key("c"), "options alone name no file");
        assert_eq!(all["d"], "one.png", "an empty line keeps the earlier name");
        assert!(!all.contains_key("e"), "a redefinition drops the old map");
    }

    #[test]
    fn colours_numbers_and_legacy_shininess() {
        let all =
            read("newmtl a\nKd 0.5\nNs 250\nKs 1 0 0\nbogus 1 2 3\nnewmtl b\nPr 0.25\nNs 0\n");
        let a = &all["a"];
        assert_eq!(a.base_color, [0.5; 3]);
        assert_eq!(a.roughness, 0.5, "1 - sqrt(250 / 1000)");
        assert!((a.specular - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(all["b"].roughness, 0.25, "`Pr` wins over `Ns`");
    }

    #[test]
    fn emission_above_one_becomes_colour_and_strength() {
        let all = read("newmtl a\nKe 6 3 0\nnewmtl b\nKe 0.5 0.25 0\n");
        assert_eq!(
            (all["a"].emission, all["a"].emission_strength),
            ([1.0, 0.5, 0.0], 6.0)
        );
        assert_eq!(
            (all["b"].emission, all["b"].emission_strength),
            ([0.5, 0.25, 0.0], 1.0)
        );
    }

    #[test]
    fn emission_at_most_one_keeps_its_colour() {
        let all = read("newmtl a\nKe 0.75 0.5 0\nnewmtl b\nKe 1 1 1\n");
        assert_eq!(
            (all["a"].emission, all["a"].emission_strength),
            ([0.75, 0.5, 0.0], 1.0)
        );
        assert_eq!(
            (all["b"].emission, all["b"].emission_strength),
            ([1.0; 3], 1.0)
        );
    }

    #[test]
    fn a_library_defines_at_most_max_materials() {
        let text: String = (0..MAX_MATERIALS + 10)
            .map(|i| format!("newmtl m{i}\n"))
            .collect();
        assert_eq!(read(&text).len(), MAX_MATERIALS);
    }

    #[test]
    fn bad_numbers_keep_the_default() {
        let all = read("newmtl a\nKd nan 0 0\nPm inf\nPr x\nKd 2 -1 0.5\n");
        let d = Material::new("a");
        assert_eq!(all["a"].metallic, d.metallic);
        assert_eq!(all["a"].roughness, d.roughness);
        assert_eq!(all["a"].base_color, [1.0, 0.0, 0.5], "clamped");
    }
}
