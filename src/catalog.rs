//! Catalogue complet envoye au frontend au demarrage.
//!
//! Source de verite : le `Dataset` actif (Docs du jeu si disponibles, sinon
//! `data.rs`). L'interface ne code en dur ni les articles, ni les recettes.

use serde::Serialize;

use crate::data;
use crate::engine;
use crate::game::GameState;

#[derive(Serialize)]
pub struct CategoryOut {
    pub key: &'static str,
    pub color: &'static str,
}

#[derive(Serialize)]
pub struct ItemOut {
    pub key: &'static str,
    pub label: &'static str,
    pub cat: &'static str,
    pub color: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowDefOut {
    pub item: &'static str,
    pub label: &'static str,
    pub color: &'static str,
    pub qty: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeOut {
    pub key: &'static str,
    pub out: &'static str,
    pub label: &'static str,
    pub color: &'static str,
    pub out_qty: f64,
    pub machine: &'static str,
    pub tier: i64,
    pub power: f64,
    pub alt: bool,
    pub locked: bool,
    pub inputs: Vec<FlowDefOut>,
    pub byproduct: Option<FlowDefOut>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RawOut {
    pub key: &'static str,
    pub label: &'static str,
    pub color: &'static str,
    pub tier: i64,
    pub yield_per_min: f64,
    pub machine: &'static str,
    pub power: f64,
}

#[derive(Serialize)]
pub struct MachineOut {
    pub name: &'static str,
    pub power: f64,
}

#[derive(Serialize)]
pub struct TierOut {
    pub n: i64,
    pub name: &'static str,
    pub phase: Option<&'static str>,
    pub desc: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanOut {
    pub tier: i64,
    pub out: &'static str,
    pub out_label: &'static str,
    pub out_color: &'static str,
    pub qty: f64,
    pub name: &'static str,
    pub why: &'static str,
    pub summary: engine::PlanSummary,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub categories: Vec<CategoryOut>,
    pub items: Vec<ItemOut>,
    pub raw: Vec<RawOut>,
    pub recipes: Vec<RecipeOut>,
    pub machines: Vec<MachineOut>,
    pub tiers: Vec<TierOut>,
    pub plans: Vec<PlanOut>,
    pub default_target: String,
    pub default_rate: f64,
    pub default_tier: i64,
    pub source: &'static str,
    pub game: Option<GameState>,
}

fn flow(item: &'static str, qty: f64) -> FlowDefOut {
    FlowDefOut {
        item,
        label: data::label(item),
        color: data::color(item),
        qty,
    }
}

pub fn catalog(game: Option<&GameState>) -> Catalog {
    let ds = data::dataset();
    let is_docs = ds.recipes.len() > data::RECIPES.len();
    let motor_ok = data::find_recipe("motor").is_some()
        && game.map(|g| g.has_recipe("motor")).unwrap_or(true);
    let default_target = if motor_ok {
        "motor".to_string()
    } else {
        ds.recipes
            .iter()
            .enumerate()
            .find(|(i, _)| {
                game.map(|g| g.has_recipe(data::recipe_key(*i)))
                    .unwrap_or(true)
            })
            .map(|(_, r)| r.out.to_string())
            .or_else(|| ds.recipes.first().map(|r| r.out.to_string()))
            .unwrap_or_default()
    };
    let default_rate = data::find_recipe(&default_target)
        .map(|r| r.out_qty)
        .filter(|q| *q > 0.0)
        .unwrap_or(7.5);

    Catalog {
        categories: data::CATEGORIES
            .iter()
            .map(|&(key, color)| CategoryOut { key, color })
            .collect(),
        items: ds
            .items
            .iter()
            .map(|i| ItemOut {
                key: i.key,
                label: i.label,
                cat: i.cat,
                color: data::category_color(i.cat),
            })
            .collect(),
        raw: ds
            .raw
            .iter()
            .map(|r| RawOut {
                key: r.key,
                label: data::label(r.key),
                color: data::color(r.key),
                tier: r.tier,
                yield_per_min: r.yield_per_min,
                machine: r.machine,
                power: r.power,
            })
            .collect(),
        recipes: ds
            .recipes
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let key = data::recipe_key(i);
                RecipeOut {
                    key,
                    out: r.out,
                    label: data::label(r.out),
                    color: data::color(r.out),
                    out_qty: r.out_qty,
                    machine: r.machine,
                    tier: r.tier,
                    power: data::machine_power(r.machine),
                    alt: data::recipe_is_alt(i),
                    locked: game.map(|g| !g.has_recipe(key)).unwrap_or(false),
                    inputs: r.inputs.iter().map(|&(i, q)| flow(i, q)).collect(),
                    byproduct: r.byproduct.map(|(i, q)| flow(i, q)),
                }
            })
            .collect(),
        machines: ds
            .machines
            .iter()
            .map(|&(name, power)| MachineOut { name, power })
            .collect(),
        tiers: data::TIERS
            .iter()
            .map(|t| TierOut { n: t.n, name: t.name, phase: t.phase, desc: t.desc })
            .collect(),
        plans: data::PLANS
            .iter()
            .filter(|p| data::find_recipe(p.out).is_some())
            .filter(|p| {
                game.map(|g| {
                    ds.recipes
                        .iter()
                        .enumerate()
                        .any(|(i, r)| r.out == p.out && g.has_recipe(data::recipe_key(i)))
                })
                .unwrap_or(true)
            })
            .map(|p| PlanOut {
                tier: p.tier,
                out: p.out,
                out_label: data::label(p.out),
                out_color: data::color(p.out),
                qty: p.qty,
                name: p.name,
                why: p.why,
                summary: engine::plan_summary(p.out, p.qty),
            })
            .collect(),
        default_target,
        default_rate,
        default_tier: game.map(|g| g.tier).unwrap_or(4),
        source: if is_docs { "docs" } else { "integrated" },
        game: game.cloned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_integrity() {
        assert_eq!(data::ITEMS.len(), 52);
        assert_eq!(data::RECIPES.len(), 41);
        assert_eq!(data::RAW.len(), 10);
        assert_eq!(data::TIERS.len(), 10);
        assert_eq!(data::PLANS.len(), 23);

        for r in data::RECIPES {
            assert!(data::find_item(r.out).is_some(), "sortie inconnue : {}", r.out);
            assert!(data::MACHINES.iter().any(|(m, _)| *m == r.machine),
                    "machine inconnue : {}", r.machine);
            for &(i, _) in r.inputs {
                assert!(data::find_item(i).is_some(), "entree inconnue : {i}");
            }
            if let Some((b, _)) = r.byproduct {
                assert!(data::find_item(b).is_some(), "sous-produit inconnu : {b}");
            }
        }

        for p in data::PLANS {
            assert!(data::find_recipe(p.out).is_some(), "plan sans recette : {}", p.out);
        }

        let c = catalog(None);
        assert_eq!(c.items.len(), data::ITEMS.len());
        assert_eq!(c.recipes.len(), data::RECIPES.len());
        assert_eq!(c.plans.len(), data::PLANS.len());
        assert!(data::find_recipe(&c.default_target).is_some());
    }

    /// Outil de developpement : exporte les donnees reelles pour l'apercu HTML.
    #[test]
    #[ignore = "genere tools/preview/*.json pour l'aperçu navigateur"]
    fn dump_ui_fixture() {
        std::fs::create_dir_all("tools/preview").unwrap();
        let game = crate::docs::find_docs()
            .and_then(|p| crate::docs::load(&p).ok())
            .and_then(|idx| {
                crate::game::latest_save().and_then(|s| crate::game::load(&s, &idx).ok())
            });
        std::fs::write(
            "tools/preview/catalog.json",
            serde_json::to_string(&catalog(game.as_ref())).unwrap(),
        )
        .unwrap();
        let cases = [
            ("ironPlate", 20.0),
            ("wire", 30.0),
            ("concrete", 15.0),
            ("RIP", 5.0),
            ("motor", 5.0),
            ("HMF", 1.0),
            ("plastic", 20.0),
            ("fuel", 40.0),
        ];
        for (out, rate) in cases {
            if data::find_recipe(out).is_none() {
                continue;
            }
            let s = engine::solution(out, rate, 4);
            std::fs::write(
                format!("tools/preview/solve-{out}.json"),
                serde_json::to_string(&s).unwrap(),
            )
            .unwrap();
        }
    }
}
