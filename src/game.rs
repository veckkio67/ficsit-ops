//! Etat de la partie : jointure entre la sauvegarde et les Docs du jeu.
//!
//! Fournit les deblocages reels (schemas, recherche MAM), le tier courant,
//! les ressources presentes et l'usine deja construite.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::data;
use crate::docs::DocsIndex;
use crate::sav::{self, PropValue, SaveObject, SaveFile};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SaveEntry {
    pub path: String,
    pub file_name: String,
    pub save_name: String,
    pub session_name: String,
    pub play_seconds: i64,
    pub saved_at: String,
    pub build_version: i32,
    pub modded: bool,
    pub size_bytes: u64,
    pub modified: i64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BuildingCount {
    pub class: String,
    pub label: String,
    pub count: u64,
    pub power: f64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RecipeCount {
    pub recipe: String,
    pub label: String,
    pub count: u64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NodeInfo {
    pub purity: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorCount {
    pub class: String,
    pub label: String,
    pub count: u64,
    pub unit_power: f64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub save_path: String,
    pub save_name: String,
    pub session_name: String,
    pub map_name: String,
    pub play_seconds: i64,
    pub saved_at: String,
    pub build_version: i32,
    pub is_modded: bool,
    pub tier: i64,
    pub purchased_schematics: Vec<String>,
    pub research_trees: Vec<String>,
    pub unlocked_recipes: Vec<String>,
    pub unlocked_items: Vec<String>,
    pub buildings: Vec<BuildingCount>,
    pub configured_recipes: Vec<RecipeCount>,
    pub nodes: Vec<NodeInfo>,
    pub generators: Vec<GeneratorCount>,
    pub storages: Vec<BuildingCount>,
    pub installed_power: f64,
    pub estimated_consumption: f64,
    pub docs_source: String,
    pub updated_at: String,
}

impl GameState {
    pub fn has_recipe(&self, key: &str) -> bool {
        self.unlocked_recipes.iter().any(|r| r == key)
    }
    pub fn has_item(&self, key: &str) -> bool {
        self.unlocked_items.iter().any(|i| i == key)
    }
}

// ---------------------------------------------------------------- decouverte

fn save_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("FactoryGame").join("Saved").join("SaveGames"));
    }
    roots
}

/// Dossier local où sont déposées les sauvegardes récupérées du serveur.
/// `list_saves()` le voit comme un dossier de joueur comme un autre.
pub fn server_save_dir() -> Option<PathBuf> {
    save_roots().into_iter().next().map(|r| r.join("server"))
}

pub fn list_saves() -> Vec<SaveEntry> {
    let mut out = Vec::new();
    for root in save_roots() {
        let Ok(dirs) = std::fs::read_dir(&root) else { continue };
        for d in dirs.flatten() {
            let path = d.path();
            if !path.is_dir() {
                continue;
            }
            let Ok(files) = std::fs::read_dir(&path) else { continue };
            for f in files.flatten() {
                let p = f.path();
                if p.extension().map(|x| x != "sav").unwrap_or(true) {
                    continue;
                }
                let Ok(meta) = f.metadata() else { continue };
                if meta.len() < 1024 {
                    continue;
                }
                let Ok(h) = sav::read_header(&p) else { continue };
                out.push(SaveEntry {
                    path: p.to_string_lossy().into_owned(),
                    file_name: p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                    save_name: h.save_name.clone(),
                    session_name: h.session_name.clone(),
                    play_seconds: h.play_seconds,
                    saved_at: format_ticks(h.saved_at_ticks),
                    build_version: h.build_version,
                    modded: h.is_modded,
                    size_bytes: meta.len(),
                    modified: meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0),
                });
            }
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

pub fn latest_save() -> Option<PathBuf> {
    list_saves().into_iter().next().map(|s| PathBuf::from(s.path))
}

// ---------------------------------------------------------------- chargement

pub fn load(path: &Path, docs: &DocsIndex) -> Result<GameState, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("lecture de la sauvegarde : {e}"))?;
    let save = sav::parse(&bytes)?;
    Ok(build(&save, path, docs))
}

fn refs(obj: &SaveObject, key: &str) -> Vec<String> {
    match obj.properties.get(key) {
        Some(PropValue::Refs(v)) => v.iter().map(|p| sav::short_class(p).to_string()).collect(),
        Some(PropValue::Ref(p)) => vec![sav::short_class(p).to_string()],
        _ => Vec::new(),
    }
}

fn ref_one(obj: &SaveObject, key: &str) -> Option<String> {
    match obj.properties.get(key) {
        Some(PropValue::Ref(p)) => Some(sav::short_class(p).to_string()),
        Some(PropValue::Str(p)) => Some(sav::short_class(p).to_string()),
        _ => None,
    }
}

fn find<'a>(objs: &'a [SaveObject], suffix: &str) -> Option<&'a SaveObject> {
    objs.iter().find(|o| o.instance_name.ends_with(suffix))
}

fn build(save: &SaveFile, path: &Path, docs: &DocsIndex) -> GameState {
    let objs = save.persistent_objects();

    let schematics = find(objs, ".SchematicManager")
        .map(|o| refs(o, "mPurchasedSchematics"))
        .unwrap_or_default();
    let research = find(objs, ".ResearchManager")
        .map(|o| refs(o, "mUnlockedResearchTrees"))
        .unwrap_or_default();
    let available = find(objs, ".RecipeManager")
        .map(|o| refs(o, "mAvailableRecipes"))
        .unwrap_or_default();

    let mut unlocked_recipes: HashSet<String> = available
        .into_iter()
        .filter(|r| docs.recipe_keys.contains(r))
        .collect();
    for s in &schematics {
        if let Some(rs) = docs.schematic_recipes.get(s) {
            for r in rs {
                if docs.recipe_keys.contains(r) {
                    unlocked_recipes.insert(r.clone());
                }
            }
        }
    }

    let mut unlocked_items: Vec<String> = Vec::new();
    {
        let ds = data::dataset();
        let mut set = HashSet::new();
        for (i, r) in ds.recipes.iter().enumerate() {
            if unlocked_recipes.contains(ds.recipe_keys[i]) {
                set.insert(r.out);
                if let Some((b, _)) = r.byproduct {
                    set.insert(b);
                }
            }
        }
        unlocked_items = set.into_iter().map(|s| s.to_string()).collect();
        unlocked_items.sort();
    }

    let tier = schematics
        .iter()
        .filter_map(|s| docs.schematic_tier.get(s).copied())
        .max()
        .unwrap_or(0);

    // ---- usine
    let mut bmap: HashMap<String, (u64, f64)> = HashMap::new();
    let mut recipes_count: HashMap<String, u64> = HashMap::new();
    let mut nodes = Vec::new();
    let mut gens: HashMap<String, u64> = HashMap::new();
    let mut storages: HashMap<String, (u64, f64)> = HashMap::new();

    for o in objs {
        let class = sav::short_class(&o.type_path);
        if class.starts_with("Build_") {
            let power = docs.building_power.get(class).copied().unwrap_or(0.0);
            if class.contains("Generator") {
                *gens.entry(class.to_string()).or_insert(0) += 1;
            } else if class.contains("Storage") {
                let e = storages.entry(class.to_string()).or_insert((0, 0.0));
                e.0 += 1;
                e.1 = power;
            } else {
                let e = bmap.entry(class.to_string()).or_insert((0, power));
                e.0 += 1;
            }
            if let Some(r) = ref_one(o, "mCurrentRecipe") {
                *recipes_count.entry(r).or_insert(0) += 1;
            }
        }
        if o.type_path.contains("BP_ResourceNode") {
            let purity = match o.properties.get("mPurityOverride") {
                Some(PropValue::Str(s)) => s.trim_start_matches("RP_").to_string(),
                _ => "Normal".to_string(),
            };
            nodes.push(NodeInfo {
                purity,
                x: o.transform.x,
                y: o.transform.y,
                z: o.transform.z,
            });
        }
    }

    let mut buildings: Vec<BuildingCount> = bmap
        .into_iter()
        .map(|(class, (count, power))| BuildingCount {
            label: docs
                .building_label
                .get(&class)
                .cloned()
                .unwrap_or_else(|| class.trim_start_matches("Build_").trim_end_matches("_C").to_string()),
            class,
            count,
            power,
        })
        .collect();
    buildings.sort_by(|a, b| b.count.cmp(&a.count));

    let mut storages: Vec<BuildingCount> = storages
        .into_iter()
        .map(|(class, (count, power))| BuildingCount {
            label: docs
                .building_label
                .get(&class)
                .cloned()
                .unwrap_or_else(|| class.trim_start_matches("Build_").trim_end_matches("_C").to_string()),
            class,
            count,
            power,
        })
        .collect();
    storages.sort_by(|a, b| b.count.cmp(&a.count));

    let mut generators: Vec<GeneratorCount> = gens
        .into_iter()
        .map(|(class, count)| GeneratorCount {
            label: docs
                .building_label
                .get(&class)
                .cloned()
                .unwrap_or_else(|| class.trim_start_matches("Build_").trim_end_matches("_C").to_string()),
            unit_power: docs.generator_power.get(&class).copied().unwrap_or(0.0),
            class,
            count,
        })
        .collect();
    generators.sort_by(|a, b| b.count.cmp(&a.count));

    let installed_power: f64 = generators.iter().map(|g| g.unit_power * g.count as f64).sum();
    let estimated_consumption: f64 = buildings
        .iter()
        .map(|b| b.power * b.count as f64)
        .sum();

    let mut configured: Vec<RecipeCount> = recipes_count
        .into_iter()
        .map(|(recipe, count)| RecipeCount {
            label: data::recipe_index_by_key(&recipe)
                .and_then(|i| data::dataset().recipes.get(i))
                .map(|r| data::label(r.out).to_string())
                .unwrap_or_else(|| {
                    recipe
                        .trim_start_matches("Recipe_")
                        .trim_end_matches("_C")
                        .to_string()
                }),
            recipe,
            count,
        })
        .collect();
    configured.sort_by(|a, b| b.count.cmp(&a.count));

    nodes.sort_by(|a, b| {
        (a.purity.as_str(), a.x as i64, a.y as i64).cmp(&(b.purity.as_str(), b.x as i64, b.y as i64))
    });

    GameState {
        save_path: path.to_string_lossy().into_owned(),
        save_name: save.header.save_name.clone(),
        session_name: save.header.session_name.clone(),
        map_name: save.header.map_name.clone(),
        play_seconds: save.header.play_seconds,
        saved_at: format_ticks(save.header.saved_at_ticks),
        build_version: save.header.build_version,
        is_modded: save.header.is_modded,
        tier,
        purchased_schematics: schematics,
        research_trees: research,
        unlocked_recipes: {
            let mut v: Vec<String> = unlocked_recipes.into_iter().collect();
            v.sort();
            v
        },
        unlocked_items,
        buildings,
        configured_recipes: configured,
        nodes,
        generators,
        storages,
        installed_power,
        estimated_consumption,
        docs_source: docs.path.clone(),
        updated_at: format_ticks(save.header.saved_at_ticks),
    }
}

// ---------------------------------------------------------------- dates

/// Convertit des ticks .NET (100 ns depuis l'an 1) en `AAAA-MM-JJ HH:MM`.
fn format_ticks(ticks: i64) -> String {
    if ticks <= 0 {
        return String::new();
    }
    let secs = (ticks - 621_355_968_000_000_000) / 10_000_000;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60
    )
}

/// Algorithme de Howard Hinnant : jours depuis 1970 -> (annee, mois, jour).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_conversion() {
        // 2025-01-01 00:00:00 UTC
        let ticks = 621_355_968_000_000_000i64 + 1_735_689_600 * 10_000_000;
        assert_eq!(format_ticks(ticks), "2025-01-01 00:00 UTC");
    }

    #[test]
    #[ignore = "necessite Docs + sauvegarde locales"]
    fn load_local_game() {
        let docs_path = crate::docs::find_docs().expect("Docs");
        let idx = crate::docs::load(&docs_path).unwrap();
        for s in list_saves().iter().take(5) {
            println!("  {} modified={} saved={}", s.file_name, s.modified, s.saved_at);
        }
        let save = latest_save().expect("sauvegarde");
        let g = load(&save, &idx).unwrap();
        println!(
            "{} | tier {} | {} schemas | {} recettes | {} batiments | {} noeuds | {:.0} MW",
            g.save_name,
            g.tier,
            g.purchased_schematics.len(),
            g.unlocked_recipes.len(),
            g.buildings.iter().map(|b| b.count).sum::<u64>(),
            g.nodes.len(),
            g.installed_power
        );
        assert!(!g.unlocked_recipes.is_empty());
    }

    #[test]
    #[ignore = "necessite Docs + sauvegarde locales"]
    fn solves_all_plans() {
        let docs_path = crate::docs::find_docs().expect("Docs");
        let idx = crate::docs::load(&docs_path).unwrap();
        let save = latest_save().expect("sauvegarde");
        let g = load(&save, &idx).unwrap();
        let c = crate::catalog::catalog(Some(&g));
        println!("catalogue : {} articles, {} recettes, {} plans", c.items.len(), c.recipes.len(), c.plans.len());
        println!("raw keys : {:?}", data::dataset().raw.iter().map(|r| r.key).collect::<Vec<_>>());
        println!("machines : {:?}", data::dataset().machines);
        let s = crate::engine::solution("ironPlate", 20.0, g.tier);
        println!("ironPlate : machines {:?} | raw {:?} | {:.1} MW",
            s.totals.machines.iter().map(|m| (m.name.clone(), m.count)).collect::<Vec<_>>(),
            s.raw.iter().map(|r| (r.item.clone(), r.rate)).collect::<Vec<_>>(),
            s.totals.power);
        for p in data::PLANS {
            let s = crate::engine::solution(p.out, p.qty, g.tier);
            assert!(s.nodes.len() > 0, "plan vide : {}", p.out);
        }
        for out in ["fuel", "plastic", "turbofuel", "packagedFuel", "water", "aluminumIngot"] {
            if data::find_item(out).is_some() {
                let _ = crate::engine::solution(out, 10.0, g.tier);
            }
        }
    }
}
