//! Catalogue officiel extrait des Docs du jeu installe
//! (`CommunityResources/Docs/<langue>.json`).
//!
//! Le fichier est un JSON UTF-16 contenant des listes de classes UE. On en
//! derive un `Dataset` complet (articles, recettes y compris alternatives,
//! machines, puissances) et un index schemas -> recettes / tier.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::data::{self, Dataset, ItemDef, RawDef, RecipeDef};

// ---------------------------------------------------------------- index

#[derive(Default)]
pub struct DocsIndex {
    pub path: String,
    /// classe de schema (ex. `Schematic_2-2_C`) -> tier technique
    pub schematic_tier: HashMap<String, i64>,
    /// classe de schema -> recettes debloquees
    pub schematic_recipes: HashMap<String, Vec<String>>,
    /// classe de recette -> tier minimal
    pub recipe_tier: HashMap<String, i64>,
    /// classe d'article (Desc_X_C) -> cle courte
    pub item_class_to_key: HashMap<String, String>,
    /// classe de recette -> libelle de machine
    pub recipe_machine: HashMap<String, String>,
    /// classe de batiment (Build_X_C) -> puissance MW
    pub building_power: HashMap<String, f64>,
    /// classe de batiment -> libelle
    pub building_label: HashMap<String, String>,
    /// classe de generateur -> puissance produite MW
    pub generator_power: HashMap<String, f64>,
    /// cles de recettes connues
    pub recipe_keys: HashSet<String>,
    /// classe d'article -> libelle
    pub item_label: HashMap<String, String>,
}

impl DocsIndex {
    pub fn find_recipe_tier(&self, key: &str) -> i64 {
        self.recipe_tier.get(key).copied().unwrap_or(0)
    }
}

// ---------------------------------------------------------------- chargement

fn decode_text(bytes: &[u8]) -> Result<String, String> {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        Ok(String::from_utf16_lossy(&units))
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        Ok(String::from_utf16_lossy(&units))
    } else {
        String::from_utf8(bytes.to_vec()).map_err(|e| format!("Docs non UTF : {e}"))
    }
}

/// Cherche le fichier Docs du jeu (Steam, Epic, variable d'environnement).
pub fn find_docs() -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("FICSIT_DOCS") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
        roots.push(p);
    }
    roots.push(PathBuf::from(
        r"C:\Program Files (x86)\Steam\steamapps\common\Satisfactory",
    ));
    roots.push(PathBuf::from(
        r"C:\Program Files\Steam\steamapps\common\Satisfactory",
    ));
    roots.push(PathBuf::from(
        r"C:\Program Files\Epic Games\Satisfactory",
    ));
    // bibliotheques Steam supplementaires
    for vdf in [
        r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf",
        r"C:\Program Files\Steam\steamapps\libraryfolders.vdf",
    ] {
        if let Ok(txt) = std::fs::read_to_string(vdf) {
            for line in txt.lines() {
                if let Some(i) = line.find("\"path\"") {
                    let rest = &line[i + 6..];
                    if let Some(a) = rest.find('"') {
                        if let Some(b) = rest[a + 1..].find('"') {
                            let p = rest[a + 1..a + 1 + b].replace("\\\\", "\\");
                            roots.push(PathBuf::from(p).join("steamapps/common/Satisfactory"));
                        }
                    }
                }
            }
        }
    }
    for root in roots {
        let docs = root.join("CommunityResources").join("Docs");
        if let Some(p) = pick_language(&docs) {
            return Some(p);
        }
    }
    None
}

fn pick_language(dir: &Path) -> Option<PathBuf> {
    for name in ["fr.json", "en-US.json"] {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    let mut found = None;
    for e in std::fs::read_dir(dir).ok()? {
        let p = e.ok()?.path();
        if p.extension().map(|x| x == "json").unwrap_or(false) {
            found = Some(p);
            break;
        }
    }
    found
}

// ---------------------------------------------------------------- outils texte

/// Extrait la classe courte d'un chemin UE : `.../Desc_X.Desc_X_C` -> `Desc_X_C`.
fn short_class(path: &str) -> &str {
    path.rsplit(['.', '/']).find(|s| !s.is_empty()).unwrap_or(path)
}

/// `Desc_IronPlate_C` -> `ironPlate` (avant alias).
fn derive_key(class: &str) -> String {
    let mut s = class;
    for prefix in ["Desc_", "Build_", "Recipe_", "Schematic_"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    if let Some(rest) = s.strip_suffix("_C") {
        s = rest;
    }
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_lowercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Alias conservant les cles historiques de `data.rs` (plans, interface).
fn canonical_key(class: &str) -> String {
    let k = derive_key(class);
    match k.as_str() {
        "oreIron" => "ironOre".into(),
        "oreCopper" => "copperOre".into(),
        "stone" => "limestone".into(),
        "liquidOil" => "crudeOil".into(),
        "oreBauxite" => "bauxite".into(),
        "oreCaterium" => "caterium".into(),
        "reinforcedIronPlate" => "RIP".into(),
        "encasedIndustrialBeam" => "EIB".into(),
        "modularFrameHeavy" => "HMF".into(),
        "heavyOilResidue" => "HOR".into(),
        _ => k,
    }
}

fn num(v: &Value, key: &str) -> f64 {
    v.get(key)
        .and_then(|x| x.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| v.get(key).and_then(|x| x.as_f64()))
        .unwrap_or(0.0)
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

/// Extrait les couples article/classe depuis un champ UE
/// `((ItemClass=".../Desc_X.Desc_X_C'",Amount=1234),...)`.
fn parse_item_amounts(s: &str, forms: &HashMap<String, String>) -> Vec<(String, f64, String)> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find("Desc_") {
        let tail = &rest[i..];
        let class_end = tail.find('.').unwrap_or(tail.len());
        let short = &tail[..class_end];
        let after = &tail[class_end..];
        // la classe complete (`Desc_X_C`) suit le point : necessaire pour la forme
        let full = after
            .get(1..)
            .unwrap_or("")
            .split(|c: char| c == '\'' || c == '"' || c == ')' || c == ',')
            .next()
            .unwrap_or("");
        let class = if full.starts_with("Desc_") { full } else { short };
        let amount = after
            .find("Amount=")
            .and_then(|j| {
                let numtxt: String = after[j + 7..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                    .collect();
                numtxt.parse::<f64>().ok()
            })
            .unwrap_or(0.0);
        let key = canonical_key(class);
        let form = forms.get(class).cloned().unwrap_or_default();
        // les fluides sont stockes en milliemes de m3
        let amount = if form == "RF_LIQUID" || form == "RF_GAS" {
            amount / 1000.0
        } else {
            amount
        };
        out.push((key, amount, class.to_string()));
        // avance apres ce couple
        let next = after.find("),").map(|k| k + 2).unwrap_or(after.len());
        rest = &after[next..];
    }
    out
}

fn parse_building_class(s: &str) -> Option<String> {
    let mut idx = 0;
    while let Some(i) = s[idx..].find("Build_") {
        let at = idx + i;
        let tail = &s[at..];
        let end = tail
            .find(|c: char| c == '\'' || c == '"')
            .unwrap_or(tail.len());
        let raw = &tail[..end];
        let class = short_class(raw);
        if class.starts_with("Build_") && class.ends_with("_C") {
            return Some(class.to_string());
        }
        idx = at + 6;
    }
    None
}

/// Extrait les classes de recettes d'un champ `mRecipes`.
fn parse_recipe_classes(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (start, _) in s.match_indices("Recipe_") {
        let tail = &s[start..];
        let end = tail
            .find(|c: char| c == '\'' || c == '"' || c == ')')
            .unwrap_or(tail.len());
        let raw = &tail[..end];
        let class = short_class(raw);
        if class.starts_with("Recipe_") && class.ends_with("_C") {
            out.push(class.to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn category_for(key: &str, class: &str, form: &str, is_raw: bool) -> &'static str {
    if is_raw {
        return "raw";
    }
    if form == "RF_LIQUID" || form == "RF_GAS" {
        return "fluid";
    }
    if class.contains("Ingot") || class.contains("Scrap") {
        return "ingot";
    }
    let elev = [
        "smartPlating",
        "versatileFramework",
        "automatedWiring",
        "modularEngine",
        "adaptiveControlUnit",
        "magneticFieldGenerator",
    ];
    if elev.contains(&key) {
        return "elev";
    }
    let elec = [
        "quickwire",
        "circuitBoard",
        "aiLimiter",
        "computer",
        "supercomputer",
        "battery",
    ];
    if elec.contains(&key) {
        return "elec";
    }
    "part"
}

// ---------------------------------------------------------------- construction

pub fn load(path: &Path) -> Result<DocsIndex, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Docs illisibles : {e}"))?;
    let txt = decode_text(&bytes)?;
    let root: Value = serde_json::from_str(&txt).map_err(|e| format!("Docs JSON invalide : {e}"))?;
    let entries = root.as_array().ok_or("Docs : format inattendu")?;

    let mut forms: HashMap<String, String> = HashMap::new();
    let mut class_label: HashMap<String, String> = HashMap::new();
    let mut buildable_power: HashMap<String, f64> = HashMap::new();
    let mut generator_power: HashMap<String, f64> = HashMap::new();
    let mut building_label: HashMap<String, String> = HashMap::new();
    let mut building_item_classes: HashSet<String> = HashSet::new();
    let mut item_classes: Vec<(String, String)> = Vec::new();
    let mut recipe_vals: Vec<&Value> = Vec::new();
    let mut schematic_vals: Vec<&Value> = Vec::new();
    let mut resource_classes: HashSet<String> = HashSet::new();

    for e in entries {
        let native = text(e, "NativeClass");
        let Some(classes) = e.get("Classes").and_then(|c| c.as_array()) else {
            continue;
        };
        if native.contains("FGItemDescriptor") {
            for c in classes {
                let class = text(c, "ClassName");
                if !class.starts_with("Desc_") {
                    continue;
                }
                let label = text(c, "mDisplayName");
                let form = text(c, "mForm").to_string();
                if !form.is_empty() {
                    forms.insert(class.to_string(), form.clone());
                }
                if !label.is_empty() {
                    class_label.insert(class.to_string(), label.to_string());
                }
                item_classes.push((class.to_string(), label.to_string()));
            }
        } else if native.contains("FGBuildingDescriptor") {
            for c in classes {
                let class = text(c, "ClassName");
                let label = text(c, "mDisplayName");
                if class.starts_with("Desc_") {
                    building_item_classes.insert(class.to_string());
                    if !label.is_empty() {
                        building_label.insert(class.to_string(), label.to_string());
                    }
                }
            }
        } else if native.contains("FGBuildable") {
            for c in classes {
                let class = text(c, "ClassName");
                let label = text(c, "mDisplayName");
                let p = num(c, "mPowerConsumption");
                if class.starts_with("Build_") && p > 0.0 {
                    buildable_power.insert(class.to_string(), p);
                }
                let prod = num(c, "mPowerProduction");
                if class.starts_with("Build_") && prod > 0.0 {
                    generator_power.insert(class.to_string(), prod);
                }
                if class.starts_with("Build_") && !label.is_empty() {
                    building_label.insert(class.to_string(), label.to_string());
                }
            }
        } else if native.contains("FGResourceDesc") {
            for c in classes {
                let class = text(c, "ClassName");
                if class.starts_with("Desc_") {
                    resource_classes.insert(class.to_string());
                    let label = text(c, "mDisplayName");
                    let form = text(c, "mForm").to_string();
                    if !form.is_empty() {
                        forms.insert(class.to_string(), form);
                    }
                    if !label.is_empty() {
                        class_label.insert(class.to_string(), label.to_string());
                    }
                    item_classes.push((class.to_string(), label.to_string()));
                }
            }
        } else if native.contains("FGRecipe") {
            for c in classes {
                if text(c, "ClassName").starts_with("Recipe_") {
                    recipe_vals.push(c);
                }
            }
        } else if native.contains("FGSchematic") {
            for c in classes {
                if text(c, "ClassName").starts_with("Schematic_") {
                    schematic_vals.push(c);
                }
            }
        }
    }

    let raw_classes: HashSet<String> = resource_classes;
    let mut idx = DocsIndex {
        path: path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    idx.item_label = class_label.clone();

    // ---- articles
    let mut items: Vec<ItemDef> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    for (class, label) in &item_classes {
        let key = canonical_key(class);
        if !seen_keys.insert(key.clone()) {
            continue;
        }
        let form = forms.get(class).map(|s| s.as_str()).unwrap_or("");
        let is_raw = raw_classes.contains(class) || data::RAW.iter().any(|r| r.key == key);
        let cat = category_for(&key, class, form, is_raw);
        let label: &'static str = Box::leak(
            if label.is_empty() { key.clone() } else { label.clone() }.into_boxed_str(),
        );
        let key: &'static str = Box::leak(key.into_boxed_str());
        items.push(ItemDef { key, label, cat });
        idx.item_class_to_key.insert(class.clone(), key.to_string());
        idx.item_label.insert(class.clone(), label.to_string());
    }

    // ---- matieres premieres
    let mut raws: Vec<RawDef> = Vec::new();
    for it in &items {
        let is_res = data::RAW.iter().any(|r| r.key == it.key)
            || idx
                .item_class_to_key
                .iter()
                .any(|(c, k)| k == it.key && raw_classes.contains(c));
        if !is_res {
            continue;
        }
        let curated = data::RAW.iter().find(|r| r.key == it.key);
        let def = curated.copied().unwrap_or_else(|| RawDef {
            key: it.key,
            tier: 0,
            yield_per_min: if it.key == "water" || it.key == "crudeOil" { 120.0 } else { 60.0 },
            machine: if it.key == "water" {
                "Extracteur d'eau"
            } else if it.key == "crudeOil" {
                "Extracteur de pétrole"
            } else {
                "Extracteur Mk1"
            },
            power: if it.key == "crudeOil" { 40.0 } else if it.key == "water" { 20.0 } else { 5.0 },
        });
        raws.push(def);
    }

    // ---- schemas
    for s in &schematic_vals {
        let class = text(s, "ClassName").to_string();
        let tier = num(s, "mTechTier") as i64;
        idx.schematic_tier.insert(class.clone(), tier);
        let mut recipes = Vec::new();
        if let Some(unlocks) = s.get("mUnlocks").and_then(|u| u.as_array()) {
            for u in unlocks {
                if let Some(r) = u.get("mRecipes").and_then(|x| x.as_str()) {
                    recipes.extend(parse_recipe_classes(r));
                }
            }
        }
        recipes.sort();
        recipes.dedup();
        idx.schematic_recipes.insert(class, recipes);
    }

    // tier par recette (le plus petit tier de milestone qui la debloque)
    let mut recipe_tier: HashMap<String, i64> = HashMap::new();
    for s in &schematic_vals {
        let class = text(s, "ClassName");
        let typ = text(s, "mType");
        let tier = num(s, "mTechTier") as i64;
        if !matches!(typ, "EST_Milestone" | "EST_Tutorial" | "EST_Custom") {
            continue;
        }
        if let Some(rs) = idx.schematic_recipes.get(class) {
            for r in rs {
                let e = recipe_tier.entry(r.clone()).or_insert(tier);
                if tier < *e {
                    *e = tier;
                }
            }
        }
    }
    idx.recipe_tier = recipe_tier;
    idx.building_power = buildable_power.clone();
    idx.building_label = building_label.clone();
    idx.generator_power = generator_power.clone();

    // ---- recettes de production
    let mut recipes: Vec<RecipeDef> = Vec::new();
    let mut recipe_keys: Vec<&'static str> = Vec::new();
    let mut recipe_alts: Vec<bool> = Vec::new();
    let mut machines_seen: HashSet<String> = HashSet::new();
    let mut machines: Vec<(&'static str, f64)> = Vec::new();

    for r in &recipe_vals {
        let class = text(r, "ClassName").to_string();
        let Some(build) = parse_building_class(text(r, "mProducedIn")) else {
            continue;
        };
        if !buildable_power.contains_key(&build) && !build.contains("Manufacturer") {
            // atelier manuel / equipement : hors planificateur
            if build.contains("WorkBench") || build.contains("Workshop") || build.contains("Equipment") {
                continue;
            }
        }
        let dur = num(r, "mManufactoringDuration").max(0.001);
        let per_min = 60.0 / dur;
        let inputs_raw = parse_item_amounts(text(r, "mIngredients"), &forms);
        if inputs_raw.is_empty() {
            continue;
        }
        let products_raw = parse_item_amounts(text(r, "mProduct"), &forms);
        if products_raw.is_empty() {
            continue;
        }
        // Les recettes de batiments (convoyeurs, poteaux, fondations...) ne
        // font pas partie des chaines de production planifiees.
        if building_item_classes.contains(&products_raw[0].2)
            || !idx.item_class_to_key.contains_key(&products_raw[0].2)
        {
            continue;
        }
        let (out_key, out_amt, _) = products_raw[0].clone();
        let out_key: &'static str = Box::leak(out_key.into_boxed_str());
        let inputs: Vec<(&'static str, f64)> = inputs_raw
            .into_iter()
            .map(|(k, a, _)| (Box::leak(k.into_boxed_str()) as &'static str, a * per_min))
            .collect();
        let byproduct = products_raw.get(1).map(|(k, a, _)| {
            (Box::leak(k.clone().into_boxed_str()) as &'static str, a * per_min)
        });
        let desc_class = build.replacen("Build_", "Desc_", 1);
        let machine_label = idx
            .building_label
            .get(&build)
            .or_else(|| idx.building_label.get(&desc_class))
            .cloned()
            .unwrap_or_else(|| build.trim_start_matches("Build_").trim_end_matches("_C").to_string());
        let machine_label: &'static str = Box::leak(machine_label.into_boxed_str());
        let power = buildable_power.get(&build).copied().unwrap_or(0.0);
        let tier = idx.find_recipe_tier(&class);
        let alt = class.contains("Alternate");
        recipes.push(RecipeDef {
            out: out_key,
            out_qty: out_amt * per_min,
            machine: machine_label,
            inputs: Box::leak(inputs.into_boxed_slice()),
            tier,
            byproduct,
        });
        let key: &'static str = Box::leak(class.clone().into_boxed_str());
        recipe_keys.push(key);
        recipe_alts.push(alt);
        idx.recipe_keys.insert(class.clone());
        idx.recipe_machine.insert(class, machine_label.to_string());
        if machines_seen.insert(machine_label.to_string()) {
            machines.push((machine_label, power));
        }
    }

    if recipes.is_empty() {
        return Err("Docs : aucune recette exploitable".into());
    }

    let mut recipe_by_out: HashMap<&'static str, Vec<usize>> = HashMap::new();
    for (i, r) in recipes.iter().enumerate() {
        recipe_by_out.entry(r.out).or_default().push(i);
    }
    // Priorite : standard non-emballage, standard, puis alternatives.
    for v in recipe_by_out.values_mut() {
        v.sort_by_key(|&i| {
            let key = recipe_keys.get(i).copied().unwrap_or("");
            let alt = recipe_alts.get(i).copied().unwrap_or(false);
            let packaged = key.contains("Packaged") || key.contains("Unpackage");
            let self_cycle = recipes[i].inputs.iter().any(|(k, _)| *k == recipes[i].out);
            (alt as u8) * 4 + (packaged as u8) * 2 + self_cycle as u8
        });
    }

    let ds = Dataset {
        items: Box::leak(items.into_boxed_slice()),
        raw: Box::leak(raws.into_boxed_slice()),
        recipes: Box::leak(recipes.into_boxed_slice()),
        machines: Box::leak(machines.into_boxed_slice()),
        recipe_keys: Box::leak(recipe_keys.into_boxed_slice()),
        recipe_alts: Box::leak(recipe_alts.into_boxed_slice()),
        recipe_by_out,
    };
    data::set_active(ds);
    Ok(idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "necessite l'installation du jeu"]
    fn load_local_docs() {
        let p = find_docs().expect("Docs introuvables");
        let idx = load(&p).unwrap();
        let ds = data::dataset();
        println!(
            "{} : {} articles, {} recettes ({} alternatives), {} machines, {} schemas",
            p.display(),
            ds.items.len(),
            ds.recipes.len(),
            ds.recipe_alts.iter().filter(|x| **x).count(),
            ds.machines.len(),
            idx.schematic_tier.len()
        );
        assert!(ds.recipes.len() > 100);
        let motor = data::find_recipe("motor").expect("recette motor");
        println!("motor: {} /min via {}", motor.out_qty, motor.machine);
        let plastic = data::find_recipe("plastic").expect("recette plastic");
        println!("plastic: {} /min, entrées {:?}, sous-produit {:?}", plastic.out_qty, plastic.inputs, plastic.byproduct);
        let known: std::collections::HashSet<&str> = ds.items.iter().map(|i| i.key).collect();
        let missing: Vec<&str> = ds.recipes.iter().filter(|r| !known.contains(r.out)).map(|r| r.out).collect();
        println!("sorties sans article : {} {:?}", missing.len(), &missing[..missing.len().min(10)]);

        // une alternative doit pouvoir etre choisie par le solveur
        let alt = ds
            .recipes
            .iter()
            .enumerate()
            .find(|(i, r)| data::recipe_is_alt(*i) && data::find_recipe(r.out).is_some())
            .map(|(i, _)| i)
            .expect("aucune alternative");
        let out = ds.recipes[alt].out;
        let pick = |item: &str| {
            if item == out {
                Some(&ds.recipes[alt])
            } else {
                data::find_recipe(item)
            }
        };
        let s = crate::engine::solution_with(out, 10.0, 8, &pick);
        let node = s.nodes.iter().find(|n| n.item == out).unwrap();
        println!("alternative {} -> {} ({})", out, data::recipe_key(alt), s.totals.power);
        assert_eq!(node.recipe.as_deref(), Some(data::recipe_key(alt)));
    }
}
