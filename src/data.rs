//! Donnees de jeu : articles, matieres premieres, recettes, paliers, plans.
//!
//! Tout est statique et sans dependance : c'est la source de verite unique,
//! servie au frontend via la commande `get_catalog`.

#[derive(Clone, Copy)]
pub struct ItemDef {
    pub key: &'static str,
    pub label: &'static str,
    pub cat: &'static str,
}

#[derive(Clone, Copy)]
pub struct RawDef {
    pub key: &'static str,
    pub tier: i64,
    /// Rendement d'un noeud normal, par minute.
    pub yield_per_min: f64,
    pub machine: &'static str,
    pub power: f64,
}

#[derive(Clone, Copy)]
pub struct RecipeDef {
    pub out: &'static str,
    pub out_qty: f64,
    pub machine: &'static str,
    pub inputs: &'static [(&'static str, f64)],
    pub tier: i64,
    pub byproduct: Option<(&'static str, f64)>,
}

#[derive(Clone, Copy)]
pub struct TierDef {
    pub n: i64,
    pub name: &'static str,
    pub phase: Option<&'static str>,
    pub desc: &'static str,
}

#[derive(Clone, Copy)]
pub struct PlanDef {
    pub tier: i64,
    pub out: &'static str,
    pub qty: f64,
    pub name: &'static str,
    pub why: &'static str,
}

pub const CATEGORIES: &[(&str, &str)] = &[
    ("raw", "#8e98a6"),
    ("ingot", "#f0913e"),
    ("part", "#cdd3da"),
    ("elec", "#74d0ba"),
    ("fluid", "#63b4e4"),
    ("elev", "#a4e56f"),
];

pub const ITEMS: &[ItemDef] = &[
    ItemDef { key: "ironOre", label: "Minerai de fer", cat: "raw" },
    ItemDef { key: "copperOre", label: "Minerai de cuivre", cat: "raw" },
    ItemDef { key: "limestone", label: "Calcaire", cat: "raw" },
    ItemDef { key: "coal", label: "Charbon", cat: "raw" },
    ItemDef { key: "sulfur", label: "Soufre", cat: "raw" },
    ItemDef { key: "bauxite", label: "Bauxite", cat: "raw" },
    ItemDef { key: "caterium", label: "Cathérium", cat: "raw" },
    ItemDef { key: "rawQuartz", label: "Quartz brut", cat: "raw" },
    ItemDef { key: "silica", label: "Silice", cat: "raw" },
    ItemDef { key: "water", label: "Eau", cat: "fluid" },
    ItemDef { key: "crudeOil", label: "Pétrole brut", cat: "fluid" },
    ItemDef { key: "HOR", label: "Résidu d'huile lourde", cat: "fluid" },
    ItemDef { key: "fuel", label: "Carburant", cat: "fluid" },
    ItemDef { key: "petroleumCoke", label: "Coke de pétrole", cat: "fluid" },
    ItemDef { key: "aluminaSolution", label: "Solution d'alumine", cat: "fluid" },
    ItemDef { key: "sulfuricAcid", label: "Acide sulfurique", cat: "fluid" },
    ItemDef { key: "ironIngot", label: "Lingot de fer", cat: "ingot" },
    ItemDef { key: "copperIngot", label: "Lingot de cuivre", cat: "ingot" },
    ItemDef { key: "cateriumIngot", label: "Lingot de cathérium", cat: "ingot" },
    ItemDef { key: "steelIngot", label: "Lingot d'acier", cat: "ingot" },
    ItemDef { key: "aluminumIngot", label: "Lingot d'aluminium", cat: "ingot" },
    ItemDef { key: "aluminumScrap", label: "Ferraille d'aluminium", cat: "ingot" },
    ItemDef { key: "ironPlate", label: "Plaque de fer", cat: "part" },
    ItemDef { key: "ironRod", label: "Tige de fer", cat: "part" },
    ItemDef { key: "screw", label: "Vis", cat: "part" },
    ItemDef { key: "wire", label: "Fil", cat: "part" },
    ItemDef { key: "cable", label: "Câble", cat: "part" },
    ItemDef { key: "concrete", label: "Béton", cat: "part" },
    ItemDef { key: "copperSheet", label: "Feuille de cuivre", cat: "part" },
    ItemDef { key: "steelBeam", label: "Poutre d'acier", cat: "part" },
    ItemDef { key: "steelPipe", label: "Tube d'acier", cat: "part" },
    ItemDef { key: "plastic", label: "Plastique", cat: "part" },
    ItemDef { key: "rubber", label: "Caoutchouc", cat: "part" },
    ItemDef { key: "RIP", label: "Plaque renforcée", cat: "part" },
    ItemDef { key: "rotor", label: "Rotor", cat: "part" },
    ItemDef { key: "stator", label: "Stator", cat: "part" },
    ItemDef { key: "motor", label: "Moteur", cat: "part" },
    ItemDef { key: "modularFrame", label: "Cadre modulaire", cat: "part" },
    ItemDef { key: "EIB", label: "Poutre industrielle encapsulée", cat: "part" },
    ItemDef { key: "HMF", label: "Cadre modulaire lourd", cat: "part" },
    ItemDef { key: "quickwire", label: "Quickwire", cat: "elec" },
    ItemDef { key: "circuitBoard", label: "Circuit imprimé", cat: "elec" },
    ItemDef { key: "aiLimiter", label: "Limiteur d'IA", cat: "elec" },
    ItemDef { key: "computer", label: "Ordinateur", cat: "elec" },
    ItemDef { key: "supercomputer", label: "Supercalculateur", cat: "elec" },
    ItemDef { key: "battery", label: "Batterie", cat: "elec" },
    ItemDef { key: "smartPlating", label: "Plaque intelligente", cat: "elev" },
    ItemDef { key: "versatileFramework", label: "Châssis polyvalent", cat: "elev" },
    ItemDef { key: "automatedWiring", label: "Câblage automatisé", cat: "elev" },
    ItemDef { key: "modularEngine", label: "Moteur modulaire", cat: "elev" },
    ItemDef { key: "adaptiveControlUnit", label: "Unité de contrôle adaptative", cat: "elev" },
    ItemDef { key: "magneticFieldGenerator", label: "Générateur de champ magnétique", cat: "elev" },
];

pub const RAW: &[RawDef] = &[
    RawDef { key: "ironOre", tier: 0, yield_per_min: 60.0, machine: "Extracteur Mk1", power: 5.0 },
    RawDef { key: "copperOre", tier: 0, yield_per_min: 60.0, machine: "Extracteur Mk1", power: 5.0 },
    RawDef { key: "limestone", tier: 0, yield_per_min: 60.0, machine: "Extracteur Mk1", power: 5.0 },
    RawDef { key: "coal", tier: 3, yield_per_min: 60.0, machine: "Extracteur Mk1", power: 5.0 },
    RawDef { key: "water", tier: 3, yield_per_min: 120.0, machine: "Extracteur d'eau", power: 20.0 },
    RawDef { key: "crudeOil", tier: 5, yield_per_min: 120.0, machine: "Extracteur de pétrole", power: 40.0 },
    RawDef { key: "sulfur", tier: 7, yield_per_min: 60.0, machine: "Extracteur Mk1", power: 5.0 },
    RawDef { key: "bauxite", tier: 7, yield_per_min: 60.0, machine: "Extracteur Mk1", power: 5.0 },
    RawDef { key: "caterium", tier: 7, yield_per_min: 60.0, machine: "Extracteur Mk1", power: 5.0 },
    RawDef { key: "rawQuartz", tier: 7, yield_per_min: 60.0, machine: "Extracteur Mk1", power: 5.0 },
];

/// Puissance (MW) et ordre d'affichage des batiments de production.
pub const MACHINES: &[(&str, f64)] = &[
    ("Fonderie", 4.0),
    ("Constructeur", 4.0),
    ("Forge", 16.0),
    ("Assembleur", 15.0),
    ("Raffinerie", 30.0),
    ("Fabricant", 55.0),
];

pub fn machine_power(name: &str) -> f64 {
    dataset()
        .machines
        .iter()
        .find(|(m, _)| *m == name)
        .map(|(_, p)| *p)
        .unwrap_or(0.0)
}

pub const RECIPES: &[RecipeDef] = &[
    RecipeDef { out: "ironIngot", out_qty: 30.0, machine: "Fonderie", inputs: &[("ironOre", 30.0)], tier: 0, byproduct: None },
    RecipeDef { out: "copperIngot", out_qty: 30.0, machine: "Fonderie", inputs: &[("copperOre", 30.0)], tier: 0, byproduct: None },
    RecipeDef { out: "cateriumIngot", out_qty: 15.0, machine: "Fonderie", inputs: &[("caterium", 45.0)], tier: 7, byproduct: None },
    RecipeDef { out: "ironPlate", out_qty: 20.0, machine: "Constructeur", inputs: &[("ironIngot", 30.0)], tier: 0, byproduct: None },
    RecipeDef { out: "ironRod", out_qty: 15.0, machine: "Constructeur", inputs: &[("ironIngot", 15.0)], tier: 0, byproduct: None },
    RecipeDef { out: "screw", out_qty: 40.0, machine: "Constructeur", inputs: &[("ironRod", 10.0)], tier: 0, byproduct: None },
    RecipeDef { out: "wire", out_qty: 30.0, machine: "Constructeur", inputs: &[("copperIngot", 15.0)], tier: 0, byproduct: None },
    RecipeDef { out: "cable", out_qty: 25.0, machine: "Constructeur", inputs: &[("wire", 75.0)], tier: 1, byproduct: None },
    RecipeDef { out: "concrete", out_qty: 15.0, machine: "Constructeur", inputs: &[("limestone", 45.0)], tier: 0, byproduct: None },
    RecipeDef { out: "copperSheet", out_qty: 10.0, machine: "Constructeur", inputs: &[("copperIngot", 20.0)], tier: 1, byproduct: None },
    RecipeDef { out: "steelBeam", out_qty: 4.0, machine: "Constructeur", inputs: &[("steelIngot", 60.0)], tier: 4, byproduct: None },
    RecipeDef { out: "steelPipe", out_qty: 20.0, machine: "Constructeur", inputs: &[("steelIngot", 60.0)], tier: 4, byproduct: None },
    RecipeDef { out: "quickwire", out_qty: 50.0, machine: "Constructeur", inputs: &[("cateriumIngot", 12.5)], tier: 7, byproduct: None },
    RecipeDef { out: "steelIngot", out_qty: 45.0, machine: "Forge", inputs: &[("ironOre", 45.0), ("coal", 45.0)], tier: 4, byproduct: None },
    RecipeDef { out: "aluminumIngot", out_qty: 60.0, machine: "Forge", inputs: &[("aluminumScrap", 90.0), ("silica", 30.0)], tier: 7, byproduct: None },
    RecipeDef { out: "RIP", out_qty: 5.0, machine: "Assembleur", inputs: &[("ironPlate", 30.0), ("screw", 60.0)], tier: 2, byproduct: None },
    RecipeDef { out: "rotor", out_qty: 5.0, machine: "Assembleur", inputs: &[("ironRod", 25.0), ("screw", 25.0)], tier: 2, byproduct: None },
    RecipeDef { out: "stator", out_qty: 5.0, machine: "Assembleur", inputs: &[("steelPipe", 30.0), ("wire", 15.0)], tier: 4, byproduct: None },
    RecipeDef { out: "motor", out_qty: 7.5, machine: "Assembleur", inputs: &[("rotor", 15.0), ("stator", 15.0)], tier: 4, byproduct: None },
    RecipeDef { out: "modularFrame", out_qty: 2.0, machine: "Assembleur", inputs: &[("RIP", 6.0), ("ironRod", 24.0)], tier: 2, byproduct: None },
    RecipeDef { out: "EIB", out_qty: 4.0, machine: "Assembleur", inputs: &[("steelBeam", 24.0), ("concrete", 120.0)], tier: 4, byproduct: None },
    RecipeDef { out: "HMF", out_qty: 1.0, machine: "Assembleur", inputs: &[("modularFrame", 8.0), ("EIB", 10.0), ("steelPipe", 30.0), ("screw", 240.0)], tier: 4, byproduct: None },
    RecipeDef { out: "circuitBoard", out_qty: 7.5, machine: "Assembleur", inputs: &[("copperSheet", 30.0), ("plastic", 15.0)], tier: 5, byproduct: None },
    RecipeDef { out: "aiLimiter", out_qty: 2.5, machine: "Assembleur", inputs: &[("copperSheet", 5.0), ("quickwire", 25.0)], tier: 6, byproduct: None },
    RecipeDef { out: "smartPlating", out_qty: 2.0, machine: "Assembleur", inputs: &[("RIP", 4.0), ("rotor", 4.0)], tier: 2, byproduct: None },
    RecipeDef { out: "versatileFramework", out_qty: 2.0, machine: "Assembleur", inputs: &[("modularFrame", 1.0), ("screw", 12.0)], tier: 3, byproduct: None },
    RecipeDef { out: "automatedWiring", out_qty: 2.0, machine: "Assembleur", inputs: &[("stator", 2.0), ("cable", 40.0)], tier: 5, byproduct: None },
    RecipeDef { out: "plastic", out_qty: 20.0, machine: "Raffinerie", inputs: &[("crudeOil", 30.0)], tier: 5, byproduct: Some(("HOR", 10.0)) },
    RecipeDef { out: "rubber", out_qty: 20.0, machine: "Raffinerie", inputs: &[("crudeOil", 30.0)], tier: 5, byproduct: Some(("HOR", 20.0)) },
    RecipeDef { out: "fuel", out_qty: 40.0, machine: "Raffinerie", inputs: &[("HOR", 40.0)], tier: 5, byproduct: None },
    RecipeDef { out: "petroleumCoke", out_qty: 60.0, machine: "Raffinerie", inputs: &[("HOR", 40.0)], tier: 5, byproduct: None },
    RecipeDef { out: "aluminaSolution", out_qty: 144.0, machine: "Raffinerie", inputs: &[("bauxite", 120.0), ("water", 180.0)], tier: 7, byproduct: Some(("silica", 40.0)) },
    RecipeDef { out: "aluminumScrap", out_qty: 360.0, machine: "Raffinerie", inputs: &[("aluminaSolution", 240.0), ("coal", 120.0)], tier: 7, byproduct: None },
    RecipeDef { out: "silica", out_qty: 150.0, machine: "Raffinerie", inputs: &[("rawQuartz", 120.0)], tier: 7, byproduct: None },
    RecipeDef { out: "sulfuricAcid", out_qty: 50.0, machine: "Raffinerie", inputs: &[("sulfur", 50.0), ("water", 50.0)], tier: 7, byproduct: None },
    RecipeDef { out: "computer", out_qty: 2.75, machine: "Fabricant", inputs: &[("circuitBoard", 20.0), ("cable", 18.0), ("plastic", 26.0), ("screw", 52.0)], tier: 6, byproduct: None },
    RecipeDef { out: "supercomputer", out_qty: 3.75, machine: "Fabricant", inputs: &[("computer", 15.0), ("aiLimiter", 7.5), ("HMF", 7.5)], tier: 7, byproduct: None },
    RecipeDef { out: "battery", out_qty: 7.5, machine: "Fabricant", inputs: &[("sulfuricAcid", 52.5), ("aluminaSolution", 37.5), ("aluminumIngot", 18.75)], tier: 7, byproduct: None },
    RecipeDef { out: "modularEngine", out_qty: 1.0, machine: "Fabricant", inputs: &[("motor", 2.0), ("rotor", 15.0), ("plastic", 10.0)], tier: 6, byproduct: None },
    RecipeDef { out: "adaptiveControlUnit", out_qty: 1.0, machine: "Fabricant", inputs: &[("automatedWiring", 2.0), ("circuitBoard", 6.0), ("plastic", 8.0)], tier: 7, byproduct: None },
    RecipeDef { out: "magneticFieldGenerator", out_qty: 1.0, machine: "Fabricant", inputs: &[("supercomputer", 2.0), ("battery", 4.0)], tier: 8, byproduct: None },
];

pub const TIERS: &[TierDef] = &[
    TierDef { n: 0, name: "Mise en service du HUB", phase: None,
        desc: "Tout est manuel : fusion au HUB, craft à la main. Choisis bien ton site de base (accès fer + cuivre + calcaire) — il conditionne toute la suite. Pose fondations, convoyeurs et ton ascenseur spatial." },
    TierDef { n: 1, name: "Bâtiment de base", phase: None,
        desc: "Premiers constructeurs : ils travaillent pendant que tu explores. Objectif : massifier plaques, tiges, fil de cuivre et béton pour enchaîner les upgrades du HUB sans retour au craft manuel." },
    TierDef { n: 2, name: "Assemblage de pièces", phase: Some("PHASE 1 · 50 × PLAQUE INTELLIGENTE"),
        desc: "Les assembleurs entrent en jeu : première chaîne multi-étages (plaques renforcées = plaques + vis). Automatise-en assez pour la première livraison d'ascenseur et garde un surplus pour les bâtiments." },
    TierDef { n: 3, name: "Énergie au charbon", phase: None,
        desc: "Basculement historique : fin des brûleurs à biomasse. Charbon + eau = 75 MW inépuisables par groupe. C'est aussi l'arrivée des pipelines : prévois large, chaque extension demandera plus de charbon que prévu." },
    TierDef { n: 4, name: "Acier avancé", phase: Some("PHASE 2 · ≈500 PLAQUE INTELLIGENTE + CHÂSSIS POLYVALENT"),
        desc: "La forge change tout : minerai + charbon -> acier, donc poutres, tubes, poutres encapsulées, stators, moteurs et cadres lourds. Le squelette de ton usine se construit ici — les vis restent le goulot éternel des cadres." },
    TierDef { n: 5, name: "Traitement du pétrole", phase: Some("PHASE 3 · ≈1 000 CÂBLAGE AUTOMATISÉ"),
        desc: "Raffineries, plastique, caoutchouc, circuits imprimés… et un vrai réseau avec les générateurs à carburant (250 MW). Attention : chaque recette produit un sous-produit d'huile lourde — tout flux doit trouver preneur (carburant ou coke)." },
    TierDef { n: 6, name: "Fabrication industrielle", phase: None,
        desc: "Les fabricants (55 MW !) cadencent l'usine : ordinateurs, limiteurs IA, moteurs modulaires. Multiplie les lignes spécialisées plutôt qu'une usine fourre-tout : les chaînes concurrentes sur le plastique deviennent réelles." },
    TierDef { n: 7, name: "Aluminium & haute technologie", phase: Some("PHASE 4 · MOTEUR MODULAIRE · UNITÉ ADAPTATIVE"),
        desc: "La chaîne alu est le boss logistique du milieu de partie : alumine -> ferraille -> lingots, avec boucles d'eau et de silice à recycler. Viennent ensuite batteries (acide) et supercalculateurs." },
    TierDef { n: 8, name: "Énergie nucléaire", phase: Some("PHASE 5 · GÉNÉRATEUR DE CHAMP MAGNÉTIQUE"),
        desc: "Gigawatts… et déchets radioactifs à confiner. Automatise batteries, générateurs de champ et stockage des déchets AVANT d'allumer le premier réacteur. Les drones gèrent les derniers kilomètres." },
    TierDef { n: 9, name: "Ficsite & SAM (fin de partie)", phase: None,
        desc: "Particules, SAM, Ficsite, encodeur quantique : la fin de partie bascule sur la recherche de projets et de nouvelles recettes. Le solveur s'arrête ici — au-delà, ce ne sont plus des ratios, c'est du projet d'ingénieur." },
];

pub const PLANS: &[PlanDef] = &[
    PlanDef { tier: 1, out: "ironPlate", qty: 20.0, name: "Ligne fer de base",
        why: "Plaques + tiges + vis pour les upgrades du HUB sans jamais revenir au craft manuel." },
    PlanDef { tier: 1, out: "wire", qty: 30.0, name: "Fil de cuivre",
        why: "Le cuivre nourrit fils et câbles : la moitié de ton électricité de départ en dépend." },
    PlanDef { tier: 1, out: "concrete", qty: 15.0, name: "Béton",
        why: "Matériau de construction n°1 : une ligne dédiée te sera utile toute la partie." },
    PlanDef { tier: 2, out: "RIP", qty: 5.0, name: "Plaques renforcées",
        why: "Première chaîne à deux étages : 2 constructeurs plaques + 2 vis pour 1 assembleur." },
    PlanDef { tier: 2, out: "rotor", qty: 5.0, name: "Rotors",
        why: "Pièce clé des équipements et des livraisons ; prévois du surplus pour le craft." },
    PlanDef { tier: 2, out: "smartPlating", qty: 2.0, name: "Plaques intelligentes",
        why: "La première pièce d'ascenseur spatial : 50 exemplaires pour la Phase 1." },
    PlanDef { tier: 3, out: "cable", qty: 25.0, name: "Câbles",
        why: "Réseau électrique et poteaux : les câbles partent trois fois plus vite que le fil." },
    PlanDef { tier: 3, out: "versatileFramework", qty: 2.0, name: "Châssis polyvalent",
        why: "Deuxième pièce d'ascenseur, demandée en grande quantité dès la Phase 2." },
    PlanDef { tier: 4, out: "steelIngot", qty: 45.0, name: "Usine à acier",
        why: "La brique de base du T4 : chaque forge mange 45 minerai + 45 charbon par minute." },
    PlanDef { tier: 4, out: "EIB", qty: 4.0, name: "Poutres encapsulées",
        why: "Gros consommateur de béton et de poutres — base des bâtiments avancés et des cadres." },
    PlanDef { tier: 4, out: "motor", qty: 7.5, name: "Moteurs",
        why: "Stators + rotors : la chaîne mixte acier / cuivre qui débloque les bâtiments rapides." },
    PlanDef { tier: 4, out: "HMF", qty: 1.0, name: "Cadres modulaires lourds",
        why: "Le goulot du milieu de partie : 240 vis/min pour un seul cadre. Usine dédiée requise." },
    PlanDef { tier: 5, out: "plastic", qty: 20.0, name: "Raffinerie plastique",
        why: "30 pétrole -> 20 plastique + 10 huile lourde : le sous-produit doit partir en carburant." },
    PlanDef { tier: 5, out: "circuitBoard", qty: 7.5, name: "Circuits imprimés",
        why: "Le pont plastique / cuivre. Toute l'électronique à venir en dépend — double la ligne." },
    PlanDef { tier: 5, out: "automatedWiring", qty: 2.0, name: "Câblage automatisé",
        why: "Stator + 40 câbles par pièce : la Phase 3 en mange ≈1 000." },
    PlanDef { tier: 6, out: "computer", qty: 2.75, name: "Ordinateurs",
        why: "Le goulot avant les supercalculateurs : circuits, câbles, plastique et vis réunis." },
    PlanDef { tier: 6, out: "modularEngine", qty: 1.0, name: "Moteurs modulaires",
        why: "2 moteurs + 15 rotors par pièce : une chaîne rotor-only en plus de ta ligne principale." },
    PlanDef { tier: 6, out: "aiLimiter", qty: 2.5, name: "Limiteurs d'IA",
        why: "Le prérequis des supercalculateurs : feuilles de cuivre + quickwire (cathérium)." },
    PlanDef { tier: 7, out: "aluminumIngot", qty: 60.0, name: "Chaîne aluminium",
        why: "Alumine -> ferraille -> lingots, avec boucles d'eau et silice recyclées. Chantier majeur." },
    PlanDef { tier: 7, out: "battery", qty: 7.5, name: "Batteries",
        why: "Acide sulfurique + alumine + aluminium : réserve d'énergie portable et drones." },
    PlanDef { tier: 7, out: "supercomputer", qty: 3.75, name: "Supercalculateurs",
        why: "Objectif réaliste du palier : 1 à 2 fabricants suffisent pour la Phase 5." },
    PlanDef { tier: 8, out: "adaptiveControlUnit", qty: 1.0, name: "Unités de contrôle adaptative",
        why: "Câblage automatisé + circuits + plastique : la clé des livraisons de Phase 5." },
    PlanDef { tier: 8, out: "magneticFieldGenerator", qty: 1.0, name: "Générateur de champ magnétique",
        why: "Supercalculateurs + batteries : la pièce phare de la Phase 5, avant les réacteurs." },
];

// ------------------------------------------------------------ jeu de donnees actif

/// Jeu de donnees utilise par le moteur. La version integree (ci-dessus) sert de
/// repli ; `docs.rs` peut installer un jeu complet issu des Docs du jeu.
pub struct Dataset {
    pub items: &'static [ItemDef],
    pub raw: &'static [RawDef],
    pub recipes: &'static [RecipeDef],
    pub machines: &'static [(&'static str, f64)],
    /// Cle de la classe de recette (ex. `Recipe_IronPlate_C`), parallele a `recipes`.
    pub recipe_keys: &'static [&'static str],
    /// Vrai si la recette est une alternative.
    pub recipe_alts: &'static [bool],
    pub recipe_by_out: std::collections::HashMap<&'static str, Vec<usize>>,
}

static ACTIVE: std::sync::OnceLock<Dataset> = std::sync::OnceLock::new();
static BUILTIN: std::sync::OnceLock<Dataset> = std::sync::OnceLock::new();

fn builtin() -> &'static Dataset {
    BUILTIN.get_or_init(|| {
        let keys: Vec<&'static str> = RECIPES.iter().map(|r| r.out).collect();
        let alts = vec![false; RECIPES.len()];
        let mut by_out: std::collections::HashMap<&'static str, Vec<usize>> =
            std::collections::HashMap::new();
        for (i, r) in RECIPES.iter().enumerate() {
            by_out.entry(r.out).or_default().push(i);
        }
        Dataset {
            items: ITEMS,
            raw: RAW,
            recipes: RECIPES,
            machines: MACHINES,
            recipe_keys: Box::leak(keys.into_boxed_slice()),
            recipe_alts: Box::leak(alts.into_boxed_slice()),
            recipe_by_out: by_out,
        }
    })
}

/// Installe le jeu de donnees issu des Docs du jeu. Sans effet si deja installe.
pub fn set_active(ds: Dataset) {
    let _ = ACTIVE.set(ds);
}

pub fn dataset() -> &'static Dataset {
    ACTIVE.get().unwrap_or_else(|| builtin())
}

pub fn find_item(key: &str) -> Option<&'static ItemDef> {
    dataset().items.iter().find(|i| i.key == key)
}

pub fn find_raw(key: &str) -> Option<&'static RawDef> {
    dataset().raw.iter().find(|r| r.key == key)
}

/// Recette standard (non alternative) pour une sortie, sinon la premiere.
pub fn find_recipe(key: &str) -> Option<&'static RecipeDef> {
    let ds = dataset();
    let idxs = ds.recipe_by_out.get(key)?;
    let i = idxs
        .iter()
        .copied()
        .find(|&i| !ds.recipe_alts.get(i).copied().unwrap_or(false))
        .unwrap_or(idxs[0]);
    ds.recipes.get(i)
}

pub fn recipes_for(key: &str) -> Vec<&'static RecipeDef> {
    let ds = dataset();
    ds.recipe_by_out
        .get(key)
        .map(|v| v.iter().filter_map(|&i| ds.recipes.get(i)).collect())
        .unwrap_or_default()
}

pub fn recipe_index_by_key(key: &str) -> Option<usize> {
    let ds = dataset();
    ds.recipe_keys.iter().position(|k| *k == key)
}

pub fn recipe_key(idx: usize) -> &'static str {
    dataset().recipe_keys.get(idx).copied().unwrap_or("")
}

pub fn recipe_is_alt(idx: usize) -> bool {
    dataset().recipe_alts.get(idx).copied().unwrap_or(false)
}

pub fn recipe_key_for(r: &RecipeDef) -> &'static str {
    let ds = dataset();
    ds.recipes
        .iter()
        .position(|x| std::ptr::eq(x, r))
        .map(|i| ds.recipe_keys.get(i).copied().unwrap_or(""))
        .unwrap_or("")
}

pub fn label(key: &str) -> &'static str {
    find_item(key).map(|i| i.label).unwrap_or("?")
}

pub fn color(key: &str) -> &'static str {
    find_item(key)
        .and_then(|i| CATEGORIES.iter().find(|(c, _)| *c == i.cat))
        .map(|(_, col)| *col)
        .unwrap_or("#888888")
}

pub fn category_color(cat: &str) -> &'static str {
    CATEGORIES
        .iter()
        .find(|(c, _)| *c == cat)
        .map(|(_, col)| *col)
        .unwrap_or("#888888")
}
