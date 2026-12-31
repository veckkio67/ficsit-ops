//! Lecture native des sauvegardes Satisfactory (format v13/v14, jeu 1.x).
//!
//! Portage cible du parseur de reference (MIT, etothepii4/satisfactory-file-parser) :
//! en-tete, chunks zlib, bloc de versions 1.2, validation de grille, niveaux,
//! TOC et proprietes UE. On ne conserve que les donnees utiles au planificateur.

use std::collections::HashMap;
use std::io::Read;

// ---------------------------------------------------------------- modele

#[derive(Clone, Debug, Default)]
pub struct SaveHeader {
    pub header_version: i32,
    pub save_version: i32,
    pub build_version: i32,
    pub save_name: String,
    pub map_name: String,
    pub session_name: String,
    pub play_seconds: i64,
    pub saved_at_ticks: i64,
    pub is_modded: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Transform {
    /// position monde (cm)
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Debug)]
pub enum PropValue {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Ref(String),
    Refs(Vec<String>),
}

#[derive(Clone, Debug, Default)]
pub struct SaveObject {
    pub type_path: String,
    pub instance_name: String,
    pub is_actor: bool,
    pub transform: Transform,
    pub properties: HashMap<String, PropValue>,
}

#[derive(Clone, Debug, Default)]
pub struct Level {
    pub name: String,
    pub objects: Vec<SaveObject>,
}

#[derive(Clone, Debug, Default)]
pub struct SaveFile {
    pub header: SaveHeader,
    pub levels: Vec<Level>,
}

impl SaveFile {
    /// Tous les objets du niveau persistant (l'usine principale).
    pub fn persistent_objects(&self) -> &[SaveObject] {
        for l in &self.levels {
            if l.name == self.header.map_name {
                return &l.objects;
            }
        }
        &[]
    }
}

// ---------------------------------------------------------------- lecteur

struct R<'a> {
    b: &'a [u8],
    p: usize,
}

type Res<T> = Result<T, String>;

impl<'a> R<'a> {
    fn new(b: &'a [u8]) -> Self { R { b, p: 0 } }
    fn need(&self, n: usize) -> Res<()> {
        if self.p + n > self.b.len() {
            Err(format!("fin de fichier inattendue a l'offset {} (+{})", self.p, n))
        } else {
            Ok(())
        }
    }
    fn u8(&mut self) -> Res<u8> {
        self.need(1)?;
        let v = self.b[self.p];
        self.p += 1;
        Ok(v)
    }
    fn i8(&mut self) -> Res<i8> { Ok(self.u8()? as i8) }
    fn u16(&mut self) -> Res<u16> {
        self.need(2)?;
        let v = u16::from_le_bytes([self.b[self.p], self.b[self.p + 1]]);
        self.p += 2;
        Ok(v)
    }
    fn i32(&mut self) -> Res<i32> {
        self.need(4)?;
        let v = i32::from_le_bytes(self.b[self.p..self.p + 4].try_into().unwrap());
        self.p += 4;
        Ok(v)
    }
    fn u32(&mut self) -> Res<u32> { Ok(self.i32()? as u32) }
    fn i64(&mut self) -> Res<i64> {
        self.need(8)?;
        let v = i64::from_le_bytes(self.b[self.p..self.p + 8].try_into().unwrap());
        self.p += 8;
        Ok(v)
    }
    fn u64(&mut self) -> Res<u64> { Ok(self.i64()? as u64) }
    fn f32(&mut self) -> Res<f32> { Ok(f32::from_bits(self.u32()?)) }
    fn f64(&mut self) -> Res<f64> { Ok(f64::from_bits(self.u64()?)) }
    fn skip(&mut self, n: usize) -> Res<()> {
        self.need(n)?;
        self.p += n;
        Ok(())
    }
    fn fstr(&mut self) -> Res<String> {
        let n = self.i32()?;
        if n == 0 {
            return Ok(String::new());
        }
        if n > 0 {
            let n = n as usize;
            self.need(n)?;
            let s = String::from_utf8_lossy(&self.b[self.p..self.p + n - 1]).into_owned();
            self.p += n;
            Ok(s)
        } else {
            let n = (-n) as usize;
            self.need(n * 2)?;
            let units: Vec<u16> = self.b[self.p..self.p + n * 2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let s = String::from_utf16_lossy(&units[..units.len().saturating_sub(1)]);
            self.p += n * 2;
            Ok(s)
        }
    }
    fn guid(&mut self) -> Res<()> { self.skip(16) }
}

// ---------------------------------------------------------------- en-tete

fn parse_header(r: &mut R) -> Res<SaveHeader> {
    let header_version = r.i32()?;
    if !(13..=14).contains(&header_version) {
        return Err(format!("version d'en-tete non prise en charge : {header_version}"));
    }
    let save_version = r.i32()?;
    let build_version = r.i32()?;
    let save_name = if header_version >= 14 { r.fstr()? } else { String::new() };
    let map_name = r.fstr()?;
    let _map_options = r.fstr()?;
    let session_name = r.fstr()?;
    let play_seconds = r.i32()? as i64;
    let saved_at_ticks = r.i64()?;
    let _visibility = r.u8()?;
    let _editor_version = r.i32()?;
    let _mod_metadata = r.fstr()?;
    let is_modded = r.i32()? != 0;
    let _save_identifier = r.fstr()?;
    let _partitioned = r.i32()?;
    if r.i32()? != 0 {
        r.guid()?;
    }
    let _creative = r.i32()?;
    Ok(SaveHeader {
        header_version,
        save_version,
        build_version,
        save_name,
        map_name,
        session_name,
        play_seconds,
        saved_at_ticks,
        is_modded,
    })
}

// ---------------------------------------------------------------- chunks

fn decompress_chunks(data: &[u8], start: usize) -> Res<Vec<u8>> {
    let mut out = Vec::new();
    let mut p = start;
    while p + 49 <= data.len() {
        let tag = u32::from_le_bytes(data[p..p + 4].try_into().unwrap());
        if tag != 0x9E2A_83C1 {
            return Err(format!("bloc compresse invalide a l'offset {p}"));
        }
        let ver = u32::from_le_bytes(data[p + 4..p + 8].try_into().unwrap());
        let (hsize, off_u, off_c) = if ver == 0x2222_2222 { (49, 25, 33) } else { (48, 24, 32) };
        let usize_ = i32::from_le_bytes(data[p + off_u..p + off_u + 4].try_into().unwrap()) as usize;
        let csize = i32::from_le_bytes(data[p + off_c..p + off_c + 4].try_into().unwrap()) as usize;
        if csize == 0 || p + hsize + csize > data.len() {
            return Err("taille de chunk invalide".into());
        }
        let mut z = flate2::read::ZlibDecoder::new(&data[p + hsize..p + hsize + csize]);
        let mut chunk = Vec::with_capacity(usize_);
        z.read_to_end(&mut chunk).map_err(|e| format!("decompression zlib : {e}"))?;
        if usize_ != 0 && chunk.len() != usize_ {
            return Err(format!("chunk decompresse de {} octets au lieu de {usize_}", chunk.len()));
        }
        out.extend_from_slice(&chunk);
        p += hsize + csize;
    }
    Ok(out)
}

// ---------------------------------------------------------------- versions

#[derive(Clone, Copy, Default)]
struct VersionData {
    #[allow(dead_code)]
    version: u32,
    #[allow(dead_code)]
    ue4: u32,
    ue5: u32,
}

fn read_version_data(r: &mut R) -> Res<VersionData> {
    let version = r.u32()?;
    let ue4 = r.u32()?;
    let ue5 = r.u32()?;
    let _licence = r.i32()?;
    let _major = r.u16()?;
    let _minor = r.u16()?;
    let _patch = r.u16()?;
    let _changelist = r.u32()?;
    let _branch = r.fstr()?;
    let count = r.i32()?;
    if count < 0 || count > 10_000 {
        return Err("conteneur de versions invalide".into());
    }
    for _ in 0..count {
        r.guid()?;
        r.i32()?;
    }
    Ok(VersionData { version, ue4, ue5 })
}

fn skip_version_data(r: &mut R) -> Res<()> {
    read_version_data(r).map(|_| ())
}

// ---------------------------------------------------------------- en-tete seul

/// Lit uniquement l'en-tete (rapide, sans decompression).
pub fn parse_header_only(bytes: &[u8]) -> Res<SaveHeader> {
    let mut r = R::new(bytes);
    parse_header(&mut r)
}

pub fn read_header(path: &std::path::Path) -> Res<SaveHeader> {
    let bytes = std::fs::read(path).map_err(|e| format!("lecture impossible : {e}"))?;
    parse_header_only(&bytes)
}

// ---------------------------------------------------------------- corps

const COMPLETE_TAG_UE5: u32 = 1012;
const SERIALIZE_OBJECT_FLAGS: i32 = 49;
const INTRODUCED_WORLD_PARTITION: i32 = 38;
const SERIALIZE_PER_OBJECT: i32 = 53;
const PER_STREAMABLE_TOC: i32 = 51;

pub fn parse(bytes: &[u8]) -> Res<SaveFile> {
    let mut r = R::new(bytes);
    let header = parse_header(&mut r)?;
    let blob = decompress_chunks(bytes, r.p)?;
    let mut b = R::new(&blob);
    let total = b.i32()?;
    if total as i64 + 8 != blob.len() as i64 {
        return Err(format!("taille de corps incoherente : {total} vs {}", blob.len()));
    }
    b.i32()?; // champ UE5 additionnel
    let body_versions = if header.save_version >= SERIALIZE_PER_OBJECT {
        read_version_data(&mut b)?
    } else {
        VersionData { version: 0, ue4: 0, ue5: 1000 }
    };

    if header.save_version >= INTRODUCED_WORLD_PARTITION {
        let grids = b.i32()?;
        if grids < 0 || grids > 10_000 {
            return Err("validation de grille invalide".into());
        }
        for _ in 0..grids {
            b.fstr()?;
            b.i32()?;
            b.u32()?;
            let children = b.u32()? as usize;
            if children > 1_000_000 {
                return Err("grille de validation invalide".into());
            }
            for _ in 0..children {
                b.fstr()?;
                b.u32()?;
            }
        }
    }

    let level_count = b.i32()?;
    if level_count < 0 || level_count > 10_000 {
        return Err("nombre de niveaux invalide".into());
    }
    let mut levels = Vec::new();
    let persistent_name = header.map_name.clone();
    for i in 0..=level_count {
        let name = if i == level_count { persistent_name.clone() } else { b.fstr()? };
        let is_persistent = name == persistent_name;
        let level = parse_level(&mut b, &name, is_persistent, &header, body_versions)
            .map_err(|e| format!("niveau {i}/{level_count} '{name}' (offset {}): {e}", b.p))?;
        levels.push(level);
    }

    // donnees de monde non resolues (ignorees)
    Ok(SaveFile { header, levels })
}

fn parse_level(
    b: &mut R,
    name: &str,
    is_persistent: bool,
    header: &SaveHeader,
    body_versions: VersionData,
) -> Res<Level> {
    // TOC
    let toc_len = b.i32()?;
    if toc_len < 0 { return Err("taille TOC negative".into()); }
    b.i32()?;
    let toc_pos = b.p;
    b.skip(toc_len as usize)?;
    // Data
    let data_len = b.i32()?;
    if data_len < 0 { return Err("taille data negative".into()); }
    b.i32()?;
    let data_pos = b.p;
    b.skip(data_len as usize)?;

    if !is_persistent && header.save_version >= PER_STREAMABLE_TOC {
        b.i32()?; // version custom du sous-niveau
    }
    if is_persistent {
        skip_destroyed_map(b)?;
    } else {
        skip_ref_list(b)?;
        if header.save_version >= SERIALIZE_PER_OBJECT {
            let has = b.i32()? >= 1;
            if has { skip_version_data(b)?; }
        }
    }
    let end_of_level = b.p;

    if !is_persistent {
        b.p = end_of_level;
        return Ok(Level { name: name.to_string(), objects: Vec::new() });
    }

    // TOC
    b.p = toc_pos;
    let count = b.i32()?;
    if count < 0 || count > 5_000_000 {
        return Err("nombre d'objets TOC invalide".into());
    }
    #[cfg(debug_assertions)]
    eprintln!("  [{name}] toc@{toc_pos} len={toc_len} data@{data_pos} len={data_len} count={count} end={end_of_level}");
    let mut objects = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let parsed = (|| -> Res<SaveObject> {
            let kind = b.i32()?;
            let type_path = b.fstr()?;
            let _root = b.fstr()?;
            let instance_name = b.fstr()?;
            if header.save_version >= SERIALIZE_OBJECT_FLAGS {
                b.u32()?;
            }
            let mut obj = SaveObject {
                type_path,
                instance_name,
                is_actor: kind == 1,
                ..Default::default()
            };
            if kind == 1 {
                let _need = b.i32()? != 0;
                // la transformation est toujours serialisee, meme si need=false
                let _rx = b.f32()?; let _ry = b.f32()?; let _rz = b.f32()?; let _rw = b.f32()?;
                obj.transform.x = b.f32()?;
                obj.transform.y = b.f32()?;
                obj.transform.z = b.f32()?;
                b.skip(12)?; // echelle
                let _placed = b.i32()?;
            } else if kind == 0 {
                let _parent = b.fstr()?;
            } else {
                return Err(format!("type d'objet inconnu {kind}"));
            }
            Ok(obj)
        })();
        match parsed {
            Ok(o) => objects.push(o),
            Err(e) => return Err(format!("TOC objet #{idx} (offset {}) : {e}", b.p)),
        }
    }

    // Data
    b.p = data_pos;
    let data_count = b.i32()?;
    if data_count != count {
        return Err(format!("TOC ({count}) et data ({data_count}) incoherents"));
    }
    let complete = body_versions.ue5 >= COMPLETE_TAG_UE5;
    for (idx, obj) in objects.iter_mut().enumerate() {
        if header.save_version >= INTRODUCED_WORLD_PARTITION {
            let _obj_version = b.i32()?;
        }
        if header.save_version >= INTRODUCED_WORLD_PARTITION {
            b.i32()?; // migration
        }
        let size = b.i32()?;
        if size < 0 { return Err("taille d'objet negative".into()); }
        let start = b.p;
        let payload_end = start + size as usize;
        if payload_end > b.b.len() {
            return Err("objet hors limites".into());
        }
        if obj.is_actor {
            b.fstr()?; // parent level
            b.fstr()?; // parent path
            let comps = b.i32()?;
            if comps < 0 || comps > 1_000_000 {
                return Err("nombre de composants invalide".into());
            }
            for _ in 0..comps {
                b.fstr()?;
                b.fstr()?;
            }
        }
        if let Err(e) = parse_uobject(b, obj, complete, payload_end) {
            return Err(format!(
                "objet #{idx} {} ({}) : {e}",
                obj.instance_name, obj.type_path
            ));
        }
        b.p = payload_end;
        if header.save_version >= SERIALIZE_PER_OBJECT {
            let has = b.i32()? == 1;
            if has { skip_version_data(b)?; }
        }
    }

    b.p = end_of_level;
    Ok(Level { name: name.to_string(), objects })
}

fn skip_destroyed_map(b: &mut R) -> Res<()> {
    let count = b.i32()?;
    if count < 0 || count > 1_000_000 {
        return Err("carte d'acteurs detruits invalide".into());
    }
    for _ in 0..count {
        b.fstr()?;
        let n = b.i32()?;
        if n < 0 || n > 1_000_000 { return Err("liste d'acteurs detruits invalide".into()); }
        for _ in 0..n {
            b.fstr()?;
            b.fstr()?;
        }
    }
    Ok(())
}

fn skip_ref_list(b: &mut R) -> Res<()> {
    let n = b.i32()?;
    if n < 0 || n > 1_000_000 { return Err("liste de references invalide".into()); }
    for _ in 0..n {
        b.fstr()?;
        b.fstr()?;
    }
    Ok(())
}

// ---------------------------------------------------------------- proprietes

fn parse_uobject(b: &mut R, obj: &mut SaveObject, complete: bool, end: usize) -> Res<()> {
    if complete {
        b.u8()?; // byte de controle de serialisation
    }
    loop {
        if b.p >= end { break; }
        if complete {
            let name = b.fstr()?;
            if name == "None" { break; }
            let node = read_tag_node(b)?;
            let binary_size = b.i32()?;
            let flags = b.u8()?;
            if flags & 1 != 0 { b.i32()?; }
            if flags & 2 != 0 { b.guid()?; }
            let vstart = b.p;
            let value = parse_value(b, &node.name, node.children.first().map(|c| c.name.as_str()), flags, &node);
            if let Some(v) = value {
                obj.properties.insert(name, v);
            }
            let vend = vstart + binary_size.max(0) as usize;
            if vend <= end {
                b.p = vend;
            } else {
                b.p = end;
            }
        } else {
            let name = b.fstr()?;
            if name == "None" { break; }
            let typ = b.fstr()?;
            let binary_size = b.i32()?;
            let _index = b.i32()?;
            let mut subtype = String::new();
            let mut byte_enum = String::new();
            match typ.as_str() {
                "ArrayProperty" => subtype = b.fstr()?,
                "StructProperty" => { subtype = b.fstr()?; b.guid()?; }
                "SetProperty" => subtype = b.fstr()?,
                "BoolProperty" => { b.u8()?; }
                "ByteProperty" => byte_enum = b.fstr()?,
                "EnumProperty" => { b.fstr()?; }
                "MapProperty" => { b.fstr()?; b.fstr()?; }
                _ => {}
            }
            // GUID optionnel
            if b.u8()? == 1 { b.guid()?; }
            let _ = byte_enum;
            let vstart = b.p;
            let value = parse_value_simple(b, &typ, &subtype);
            if let Some(v) = value {
                obj.properties.insert(name, v);
            }
            let vend = vstart + binary_size.max(0) as usize;
            b.p = if vend <= end { vend } else { end };
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct TagNode {
    name: String,
    children: Vec<TagNode>,
}

fn read_tag_node(b: &mut R) -> Res<TagNode> {
    let name = b.fstr()?;
    let count = b.i32()?;
    if count < 0 || count > 8 {
        return Err(format!("noeud de type invalide ({count} enfants)"));
    }
    let mut children = Vec::with_capacity(count as usize);
    for _ in 0..count {
        children.push(read_tag_node(b)?);
    }
    Ok(TagNode { name, children })
}

fn parse_value(
    b: &mut R,
    typ: &str,
    child: Option<&str>,
    flags: u8,
    node: &TagNode,
) -> Option<PropValue> {
    match typ {
        "BoolProperty" => Some(PropValue::Bool(flags & 0x10 != 0)),
        "ByteProperty" => {
            if node.children.is_empty() {
                b.u8().ok().map(|v| PropValue::Int(v as i64))
            } else {
                b.fstr().ok().map(PropValue::Str)
            }
        }
        "IntProperty" => b.i32().ok().map(|v| PropValue::Int(v as i64)),
        "Int8Property" => b.i8().ok().map(|v| PropValue::Int(v as i64)),
        "UInt8Property" => b.u8().ok().map(|v| PropValue::Int(v as i64)),
        "Int64Property" => b.i64().ok().map(PropValue::Int),
        "UInt32Property" => b.u32().ok().map(|v| PropValue::Int(v as i64)),
        "UInt64Property" => b.u64().ok().map(|v| PropValue::Int(v as i64)),
        "FloatProperty" | "SingleProperty" => b.f32().ok().map(|v| PropValue::Float(v as f64)),
        "DoubleProperty" => b.f64().ok().map(PropValue::Float),
        "StrProperty" | "NameProperty" => b.fstr().ok().map(PropValue::Str),
        "EnumProperty" => b.fstr().ok().map(PropValue::Str),
        "ObjectProperty" | "InterfaceProperty" => {
            let _level = b.fstr().ok()?;
            b.fstr().ok().map(PropValue::Ref)
        }
        "SoftObjectProperty" => {
            let path = b.fstr().ok()?;
            let _inst = b.fstr().ok()?;
            b.i32().ok()?;
            Some(PropValue::Str(path))
        }
        "ArrayProperty" if child == Some("ObjectProperty") => {
            let n = b.i32().ok()?;
            if n < 0 || n > 5_000_000 { return None; }
            let mut refs = Vec::with_capacity(n as usize);
            for _ in 0..n {
                let _lvl = b.fstr().ok()?;
                refs.push(b.fstr().ok()?);
            }
            Some(PropValue::Refs(refs))
        }
        _ => None,
    }
}

fn parse_value_simple(b: &mut R, typ: &str, subtype: &str) -> Option<PropValue> {
    match typ {
        "BoolProperty" => Some(PropValue::Bool(b.u8().ok()? != 0)),
        "ByteProperty" => {
            if subtype.is_empty() { b.u8().ok().map(|v| PropValue::Int(v as i64)) }
            else { b.fstr().ok().map(PropValue::Str) }
        }
        "IntProperty" => b.i32().ok().map(|v| PropValue::Int(v as i64)),
        "Int64Property" => b.i64().ok().map(PropValue::Int),
        "UInt32Property" => b.u32().ok().map(|v| PropValue::Int(v as i64)),
        "UInt64Property" => b.u64().ok().map(|v| PropValue::Int(v as i64)),
        "FloatProperty" | "SingleProperty" => b.f32().ok().map(|v| PropValue::Float(v as f64)),
        "DoubleProperty" => b.f64().ok().map(PropValue::Float),
        "StrProperty" | "NameProperty" | "EnumProperty" => b.fstr().ok().map(PropValue::Str),
        "ObjectProperty" | "InterfaceProperty" => {
            let _lvl = b.fstr().ok()?;
            b.fstr().ok().map(PropValue::Ref)
        }
        "SoftObjectProperty" => {
            let p = b.fstr().ok()?; b.fstr().ok()?; b.i32().ok()?; Some(PropValue::Str(p))
        }
        "ArrayProperty" if subtype == "ObjectProperty" => {
            let n = b.i32().ok()?;
            if n < 0 || n > 5_000_000 { return None; }
            let mut refs = Vec::with_capacity(n as usize);
            for _ in 0..n {
                let _lvl = b.fstr().ok()?;
                refs.push(b.fstr().ok()?);
            }
            Some(PropValue::Refs(refs))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- aides

/// Derniere composante d'un chemin d'objet : `.../Schematic_2-2.Schematic_2-2_C` -> `Schematic_2-2_C`.
pub fn short_class(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or(path)
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_save() -> Option<String> {
        if let Ok(p) = std::env::var("FICSIT_SAVE") {
            return Some(p);
        }
        let base = std::env::var("LOCALAPPDATA").ok()?;
        let root = format!("{base}\\FactoryGame\\Saved\\SaveGames");
        let mut best: Option<(std::time::SystemTime, String)> = None;
        for dir in std::fs::read_dir(root).ok()?.flatten() {
            for e in std::fs::read_dir(dir.path()).ok()?.flatten() {
                let p = e.path();
                if p.extension().map(|x| x == "sav").unwrap_or(false) {
                    let t = e.metadata().ok()?.modified().ok()?;
                    if best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) {
                        best = Some((t, p.to_string_lossy().into_owned()));
                    }
                }
            }
        }
        best.map(|(_, p)| p)
    }

    #[test]
    #[ignore = "lit une sauvegarde locale"]
    fn parse_local_save() {
        let path = sample_save().expect("aucune sauvegarde locale");
        let bytes = std::fs::read(&path).unwrap();
        let save = parse(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
        println!(
            "{} | session {} | {} niveaux | {} objets persistants | build {}",
            save.header.save_name,
            save.header.session_name,
            save.levels.len(),
            save.persistent_objects().len(),
            save.header.build_version
        );
        let objs = save.persistent_objects();
        let find = |suffix: &str| objs.iter().find(|o| o.instance_name.ends_with(suffix));
        if let Some(sm) = find(".SchematicManager") {
            if let Some(PropValue::Refs(r)) = sm.properties.get("mPurchasedSchematics") {
                println!("schematics achetes : {}", r.len());
            }
        }
        if let Some(rm) = find(".ResearchManager") {
            if let Some(PropValue::Refs(r)) = rm.properties.get("mUnlockedResearchTrees") {
                println!("arbres de recherche : {}", r.len());
            }
        }
        let nodes = objs.iter().filter(|o| o.type_path.contains("BP_ResourceNode")).count();
        let buildings = objs.iter().filter(|o| short_class(&o.type_path).starts_with("Build_")).count();
        println!("noeuds : {nodes} | batiments : {buildings}");
    }
}
