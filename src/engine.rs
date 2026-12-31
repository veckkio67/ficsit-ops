//! Moteur de resolution des chaines de production.
//!
//! Portage fidele du solveur Python d'origine : on demande le produit final a
//! un debit donne, on deroule recursivement les recettes, puis on agrege les
//! machines et l'energie necessaires.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::data;

// ------------------------------------------------------------ graphe interne

#[derive(Clone)]
pub struct GNode {
    pub item: String,
    pub raw: bool,
    pub ext: bool,
    pub rate: Option<f64>,
    pub count: Option<f64>,
    pub rec: Option<&'static data::RecipeDef>,
    pub d: usize,
}

#[derive(Clone)]
pub struct Edge {
    pub src: String,
    pub dst: String,
    pub rate: f64,
}

pub struct Graph {
    pub out: String,
    pub rate: f64,
    pub nodes: HashMap<String, GNode>,
    pub edges: Vec<Edge>,
    pub raw: HashMap<String, f64>,
    pub byp: HashMap<String, f64>,
    pub ext: HashMap<String, f64>,
    /// Debits demandes par article (conserve pour les tests de reference).
    #[allow(dead_code)]
    pub need: HashMap<String, f64>,
}

struct Build {
    raw: HashMap<String, f64>,
    byp: HashMap<String, f64>,
    ext: HashMap<String, f64>,
    need: HashMap<String, f64>,
    nodes: HashMap<String, GNode>,
    edges: Vec<Edge>,
    /// Articles en cours de resolution : coupe les cycles de recettes.
    visiting: Vec<&'static str>,
}

/// Choix des recettes : une recette par article (standard, alternative ou choix utilisateur).
pub type Picker<'a> = &'a dyn Fn(&str) -> Option<&'static data::RecipeDef>;

impl Build {
    fn new() -> Self {
        Build {
            raw: HashMap::new(),
            byp: HashMap::new(),
            ext: HashMap::new(),
            need: HashMap::new(),
            nodes: HashMap::new(),
            edges: Vec::new(),
            visiting: Vec::new(),
        }
    }

    /// Cumule les besoins en remontant les recettes depuis la sortie.
    fn req(&mut self, item: &'static str, amt: f64, pick: Picker) {
        if data::find_raw(item).is_some() {
            *self.raw.entry(item.to_string()).or_insert(0.0) += amt;
            return;
        }
        if self.visiting.contains(&item) {
            // Cycle (emballage/deballage, recettes recyclees) : entree externe.
            *self.ext.entry(item.to_string()).or_insert(0.0) += amt;
            return;
        }
        match pick(item) {
            None => {
                // Produit sans recette (ex. residu d'huile lourde) : entree externe.
                *self.ext.entry(item.to_string()).or_insert(0.0) += amt;
            }
            Some(r) => {
                *self.need.entry(item.to_string()).or_insert(0.0) += amt;
                let k = amt / r.out_qty;
                self.visiting.push(item);
                for &(i, q) in r.inputs {
                    self.req(i, q * k, pick);
                }
                self.visiting.pop();
                if let Some((bi, bq)) = r.byproduct {
                    *self.byp.entry(bi.to_string()).or_insert(0.0) += bq * k;
                }
            }
        }
    }

    /// Cree le noeud et ses aretes (une seule fois par article).
    fn mk(&mut self, item: &'static str, pick: Picker) {
        if self.nodes.contains_key(item) {
            return;
        }
        let is_raw = data::find_raw(item).is_some();
        // Un article marque externe (cycle coupe) ne deploie pas sa recette,
        // sinon les aretes formeraient une boucle infinie.
        let rec = if self.ext.contains_key(item) { None } else { pick(item) };

        if is_raw {
            let rate = *self.raw.get(item).unwrap_or(&0.0);
            self.nodes.insert(
                item.to_string(),
                GNode { item: item.to_string(), raw: true, ext: false,
                        rate: Some(rate), count: None, rec: None, d: 0 },
            );
        } else if let Some(r) = rec {
            let count = *self.need.get(item).unwrap_or(&0.0) / r.out_qty;
            self.nodes.insert(
                item.to_string(),
                GNode { item: item.to_string(), raw: false, ext: false,
                        rate: None, count: Some(count), rec: Some(r), d: 0 },
            );
            for &(i, q) in r.inputs {
                self.mk(i, pick);
                self.edges.push(Edge {
                    src: i.to_string(),
                    dst: item.to_string(),
                    rate: q * count,
                });
            }
        } else {
            let rate = *self.ext.get(item).unwrap_or(&0.0);
            self.nodes.insert(
                item.to_string(),
                GNode { item: item.to_string(), raw: false, ext: true,
                        rate: Some(rate), count: None, rec: None, d: 0 },
            );
        }
    }
}

fn depth_of(
    item: &str,
    edges: &[Edge],
    memo: &mut HashMap<String, usize>,
    visiting: &mut Vec<String>,
) -> usize {
    if let Some(&v) = memo.get(item) {
        return v;
    }
    if visiting.iter().any(|v| v == item) {
        return 0; // cycle residuel : on l'ignore
    }
    visiting.push(item.to_string());
    let mut best = 0;
    for e in edges {
        if e.src == item {
            let d = depth_of(&e.dst, edges, memo, visiting) + 1;
            if d > best {
                best = d;
            }
        }
    }
    visiting.pop();
    memo.insert(item.to_string(), best);
    best
}

/// Construit le graphe complet pour `out` au debit `rate` (unites / min).
pub fn build_graph(out: &str, rate: f64) -> Graph {
    build_graph_with(out, rate, &|k| data::find_recipe(k))
}

pub fn build_graph_with(out: &str, rate: f64, pick: Picker) -> Graph {
    let mut b = Build::new();
    // `out` peut etre un produit, une matiere premiere ou une entree externe.
    let out_key = data::find_item(out).map(|i| i.key).unwrap_or("motor");
    b.req(out_key, rate, pick);
    b.mk(out_key, pick);

    // Securite : ajoute les matieres premieres jamais atteintes par mk().
    let orphans: Vec<(String, f64)> = b
        .raw
        .iter()
        .filter(|(k, _)| !b.nodes.contains_key(*k))
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    for (k, v) in orphans {
        b.nodes.insert(
            k.clone(),
            GNode { item: k, raw: true, ext: false,
                    rate: Some(v), count: None, rec: None, d: 0 },
        );
    }

    let mut memo = HashMap::new();
    let mut visiting = Vec::new();
    let keys: Vec<String> = b.nodes.keys().cloned().collect();
    for k in keys {
        let d = depth_of(&k, &b.edges, &mut memo, &mut visiting);
        if let Some(n) = b.nodes.get_mut(&k) {
            n.d = d;
        }
    }

    Graph {
        out: out_key.to_string(),
        rate,
        nodes: b.nodes,
        edges: b.edges,
        raw: b.raw,
        byp: b.byp,
        ext: b.ext,
        need: b.need,
    }
}

// ------------------------------------------------------------ totaux

#[derive(Clone)]
pub struct Totals {
    /// machine -> nombre de batiments
    pub machines: BTreeMap<String, u64>,
    /// (article matiere premiere, nombre d'extracteurs, machine)
    pub raw_machines: Vec<(String, u64, &'static str)>,
    pub power: f64,
    pub locked: i64,
    pub n_mach: u64,
}

pub fn totals(g: &Graph, tier: i64) -> Totals {
    let mut machines: BTreeMap<String, u64> = BTreeMap::new();
    let mut raw_machines = Vec::new();
    let mut power = 0.0f64;
    let mut locked = 0i64;

    for n in g.nodes.values() {
        if n.raw {
            if let Some(r) = data::find_raw(&n.item) {
                let rate = n.rate.unwrap_or(0.0);
                let c = (rate / r.yield_per_min).ceil() as u64;
                raw_machines.push((n.item.clone(), c, r.machine));
                power += c as f64 * r.power;
                if r.tier > tier {
                    locked = locked.max(r.tier);
                }
            }
        } else if n.ext {
            // Entree externe : rien a construire, juste a importer.
            continue;
        } else if let Some(r) = n.rec {
            let c = n.count.unwrap_or(0.0).ceil() as u64;
            *machines.entry(r.machine.to_string()).or_insert(0) += c;
            power += c as f64 * data::machine_power(r.machine);
            if r.tier > tier {
                locked = locked.max(r.tier);
            }
        }
    }

    let n_mach = machines.values().sum();
    Totals { machines, raw_machines, power, locked, n_mach }
}

// ------------------------------------------------------------ sortie JSON

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FlowOut {
    pub item: String,
    pub label: &'static str,
    pub color: &'static str,
    pub qty: f64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FlowReport {
    pub item: String,
    pub label: &'static str,
    pub color: &'static str,
    pub rate: f64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NodeOut {
    pub item: String,
    pub label: &'static str,
    pub color: &'static str,
    pub raw: bool,
    pub ext: bool,
    pub d: usize,
    pub rate: Option<f64>,
    pub count: Option<f64>,
    pub machine: Option<&'static str>,
    pub machine_power: Option<f64>,
    pub recipe: Option<String>,
    pub tier: Option<i64>,
    pub locked: bool,
    pub incoming: f64,
    pub inputs: Vec<FlowOut>,
    pub byproduct: Option<FlowOut>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EdgeOut {
    pub src: String,
    pub dst: String,
    pub rate: f64,
    pub color: &'static str,
    pub label: &'static str,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RawReport {
    pub item: String,
    pub label: &'static str,
    pub color: &'static str,
    pub rate: f64,
    pub machines: u64,
    pub machine: &'static str,
    pub yield_per_min: f64,
    pub power: f64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MachineCount {
    pub name: String,
    pub count: u64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RawMachineCount {
    pub item: String,
    pub count: u64,
    pub machine: &'static str,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TotalsOut {
    pub machines: Vec<MachineCount>,
    pub raw_machines: Vec<RawMachineCount>,
    pub power: f64,
    pub locked: i64,
    pub n_mach: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Solution {
    pub out: String,
    pub rate: f64,
    pub nodes: Vec<NodeOut>,
    pub edges: Vec<EdgeOut>,
    pub raw: Vec<RawReport>,
    pub byproducts: Vec<FlowReport>,
    pub external: Vec<FlowReport>,
    pub totals: TotalsOut,
    pub max_depth: usize,
}

pub fn totals_out(t: &Totals) -> TotalsOut {
    TotalsOut {
        machines: t
            .machines
            .iter()
            .map(|(name, count)| MachineCount { name: name.clone(), count: *count })
            .collect(),
        raw_machines: t
            .raw_machines
            .iter()
            .map(|(item, count, machine)| RawMachineCount {
                item: item.clone(),
                count: *count,
                machine: *machine,
            })
            .collect(),
        power: t.power,
        locked: t.locked,
        n_mach: t.n_mach,
    }
}

/// Assemble la reponse complete consommee par l'interface.
pub fn solution(out: &str, rate: f64, tier: i64) -> Solution {
    solution_with(out, rate, tier, &|k| data::find_recipe(k))
}

pub fn solution_with(out: &str, rate: f64, tier: i64, pick: Picker) -> Solution {
    let g = build_graph_with(out, rate, pick);

    // Debit entrant par article (somme des aretes).
    let mut incoming: HashMap<String, f64> = HashMap::new();
    for e in &g.edges {
        *incoming.entry(e.dst.clone()).or_insert(0.0) += e.rate;
    }

    let mut nodes: Vec<NodeOut> = g
        .nodes
        .values()
        .map(|n| {
            let rec = n.rec;
            let inputs = rec
                .map(|r| {
                    r.inputs
                        .iter()
                        .map(|&(i, q)| FlowOut {
                            item: i.to_string(),
                            label: data::label(i),
                            color: data::color(i),
                            qty: q * n.count.unwrap_or(0.0),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let byproduct = rec.and_then(|r| r.byproduct).map(|(i, q)| FlowOut {
                item: i.to_string(),
                label: data::label(i),
                color: data::color(i),
                qty: q * n.count.unwrap_or(0.0),
            });
            let item_incoming = if n.item == g.out {
                g.rate
            } else {
                *incoming.get(&n.item).unwrap_or(&0.0)
            };
            NodeOut {
                item: n.item.clone(),
                label: data::label(&n.item),
                color: data::color(&n.item),
                raw: n.raw,
                ext: n.ext,
                d: n.d,
                rate: n.rate,
                count: n.count,
                machine: rec.map(|r| r.machine),
                machine_power: rec.map(|r| data::machine_power(r.machine)),
                recipe: rec.map(|r| data::recipe_key_for(r).to_string()),
                tier: rec.map(|r| r.tier),
                locked: rec.map(|r| r.tier > tier).unwrap_or(false),
                incoming: item_incoming,
                inputs,
                byproduct,
            }
        })
        .collect();
    nodes.sort_by(|a, b| (a.d, a.label).cmp(&(b.d, b.label)));

    let mut edges: Vec<EdgeOut> = g
        .edges
        .iter()
        .map(|e| EdgeOut {
            src: e.src.clone(),
            dst: e.dst.clone(),
            rate: e.rate,
            color: data::color(&e.src),
            label: data::label(&e.src),
        })
        .collect();
    edges.sort_by(|a, b| {
        let da = g.nodes.get(&a.dst).map(|n| n.d).unwrap_or(0);
        let db = g.nodes.get(&b.dst).map(|n| n.d).unwrap_or(0);
        (da, a.rate, a.src.as_str()).partial_cmp(&(db, b.rate, b.src.as_str())).unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut raw: Vec<RawReport> = g
        .raw
        .iter()
        .filter_map(|(item, rate)| {
            let r = data::find_raw(item)?;
            Some(RawReport {
                item: item.clone(),
                label: data::label(item),
                color: data::color(item),
                rate: *rate,
                machines: (*rate / r.yield_per_min).ceil() as u64,
                machine: r.machine,
                yield_per_min: r.yield_per_min,
                power: r.power,
            })
        })
        .collect();
    raw.sort_by_key(|r| r.label);

    let mut byproducts: Vec<FlowReport> = g
        .byp
        .iter()
        .map(|(item, rate)| FlowReport {
            item: item.clone(),
            label: data::label(item),
            color: data::color(item),
            rate: *rate,
        })
        .collect();
    byproducts.sort_by_key(|r| r.label);

    let mut external: Vec<FlowReport> = g
        .ext
        .iter()
        .map(|(item, rate)| FlowReport {
            item: item.clone(),
            label: data::label(item),
            color: data::color(item),
            rate: *rate,
        })
        .collect();
    external.sort_by_key(|r| r.label);

    let max_depth = g.nodes.values().map(|n| n.d).max().unwrap_or(0);
    let t = totals(&g, tier);

    Solution {
        out: g.out.clone(),
        rate: g.rate,
        nodes,
        edges,
        raw,
        byproducts,
        external,
        totals: totals_out(&t),
        max_depth,
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PlanSummary {
    pub n_mach: u64,
    pub power: f64,
    pub raw_count: usize,
}

/// Cout "a terme" d'un plan, independant du tier courant.
pub fn plan_summary(out: &str, qty: f64) -> PlanSummary {
    plan_summary_with(out, qty, &|k| data::find_recipe(k))
}

pub fn plan_summary_with(out: &str, qty: f64, pick: Picker) -> PlanSummary {
    let g = build_graph_with(out, qty, pick);
    let t = totals(&g, 99);
    PlanSummary { n_mach: t.n_mach, power: t.power, raw_count: g.raw.len() }
}

// ------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs()))
    }

    fn cmp_map(map: &HashMap<String, f64>, exp: &serde_json::Map<String, Value>, what: &str, out: &str) {
        assert_eq!(map.len(), exp.len(), "{what} : nombre de cles ({out})");
        for (k, v) in exp {
            let got = *map.get(k).unwrap_or_else(|| panic!("{what} : {k} manquant ({out})"));
            let want = v.as_f64().unwrap();
            assert!(close(got, want), "{what} {k} ({out}) : {got} != {want}");
        }
    }

    #[test]
    fn matches_python_reference() {
        let fixture: Value =
            serde_json::from_str(include_str!("../tests/expected.json")).unwrap();
        let cases = fixture.as_array().unwrap();
        assert_eq!(cases.len(), 51);

        for c in cases {
            let out = c["out"].as_str().unwrap();
            let rate = c["rate"].as_f64().unwrap();
            let g = build_graph(out, rate);

            let exp_nodes = c["nodes"].as_object().unwrap();
            assert_eq!(g.nodes.len(), exp_nodes.len(), "nombre de noeuds ({out})");
            for (k, e) in exp_nodes {
                let n = g.nodes.get(k).unwrap_or_else(|| panic!("noeud {k} manquant ({out})"));
                assert_eq!(n.raw, e["raw"].as_bool().unwrap(), "raw {k} ({out})");
                assert_eq!(n.ext, e["ext"].as_bool().unwrap(), "ext {k} ({out})");
                assert_eq!(n.d, e["d"].as_u64().unwrap() as usize, "profondeur {k} ({out})");
                match n.rec {
                    Some(r) => assert_eq!(r.machine, e["machine"].as_str().unwrap()),
                    None => assert!(e["machine"].is_null(), "machine {k} ({out})"),
                }
                if let Some(v) = e["rate"].as_f64() {
                    assert!(close(n.rate.unwrap(), v), "rate {k} ({out})");
                }
                if let Some(v) = e["count"].as_f64() {
                    assert!(close(n.count.unwrap(), v), "count {k} ({out})");
                }
            }

            cmp_map(&g.raw, c["raw"].as_object().unwrap(), "raw", out);
            cmp_map(&g.byp, c["byp"].as_object().unwrap(), "byp", out);
            cmp_map(&g.ext, c["ext"].as_object().unwrap(), "ext", out);
            cmp_map(&g.need, c["need"].as_object().unwrap(), "need", out);

            let mut got: Vec<(String, String, f64)> = g
                .edges
                .iter()
                .map(|e| (e.src.clone(), e.dst.clone(), e.rate))
                .collect();
            got.sort_by(|a, b| (a.0.as_str(), a.1.as_str()).cmp(&(b.0.as_str(), b.1.as_str())));
            let mut exp: Vec<(String, String, f64)> = c["edges"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| {
                    (
                        e["src"].as_str().unwrap().to_string(),
                        e["dst"].as_str().unwrap().to_string(),
                        e["rate"].as_f64().unwrap(),
                    )
                })
                .collect();
            exp.sort_by(|a, b| (a.0.as_str(), a.1.as_str()).cmp(&(b.0.as_str(), b.1.as_str())));
            assert_eq!(got.len(), exp.len(), "nombre d'aretes ({out})");
            for (gv, ev) in got.iter().zip(exp.iter()) {
                assert_eq!((&gv.0, &gv.1), (&ev.0, &ev.1), "arete ({out})");
                assert!(close(gv.2, ev.2), "debit arete {}->{} ({out}) : {} != {}", gv.0, gv.1, gv.2, ev.2);
            }

            for (key, tier) in [("totals99", 99), ("totals4", 4)] {
                let e = &c[key];
                let t = totals(&g, tier);
                let exp_machines: BTreeMap<String, u64> = e["machines"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.as_u64().unwrap()))
                    .collect();
                assert_eq!(t.machines, exp_machines, "machines {key} ({out})");
                assert_eq!(t.n_mach, e["nMach"].as_u64().unwrap(), "nMach {key} ({out})");
                assert_eq!(t.locked, e["locked"].as_i64().unwrap(), "locked {key} ({out})");
                assert!(close(t.power, e["power"].as_f64().unwrap()), "power {key} ({out})");

                let exp_raw: BTreeMap<String, u64> = e["rawMachines"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(k, v)| (k.clone(), v["count"].as_u64().unwrap()))
                    .collect();
                let got_raw: BTreeMap<String, u64> = t
                    .raw_machines
                    .iter()
                    .map(|(k, c, _)| (k.clone(), *c))
                    .collect();
                assert_eq!(got_raw, exp_raw, "rawMachines {key} ({out})");
            }
        }
    }

    #[test]
    fn unknown_item_is_external() {
        let g = build_graph("HOR", 10.0);
        assert!(g.ext.contains_key("HOR"));
        assert!(g.nodes["HOR"].ext);
        assert!(g.raw.is_empty());
    }

    #[test]
    fn motor_plan_numbers() {
        let s = solution("motor", 7.5, 4);
        assert!(s.totals.n_mach > 0);
        assert!(s.totals.power > 0.0);
        assert_eq!(s.max_depth > 0, true);
    }
}
