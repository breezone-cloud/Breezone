//! Web and mobile types generated from the catalog of traits (`contracts/traits`, ADR 0013), so that
//! the three languages share one contract. This test fails when the generated files are out of
//! date; to write them again:
//!
//! `BREEZONE_WRITE_GENERATED=1 cargo test --test generated`

use breezone_server::traits::{catalog, Field, Trait};
use std::fmt::Write as _;
use std::path::PathBuf;

const HEADER: &str = "Generated from server/contracts/traits by `BREEZONE_WRITE_GENERATED=1 cargo test --test generated` (in server/): do not edit.";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// `climate.zone` → `ClimateZone`, `air_quality` → `AirQuality`.
fn pascal(s: &str) -> String {
    s.split(['.', '_']).map(|w| format!("{}{}", w[..1].to_uppercase(), &w[1..])).collect()
}

fn camel(s: &str) -> String {
    let p = pascal(s);
    format!("{}{}", p[..1].to_lowercase(), &p[1..])
}

fn ts_type(f: &Field) -> String {
    match f.kind.as_str() {
        "bool" => "boolean".to_string(),
        "integer" | "number" => "number".to_string(),
        "enum" => f.values.iter().map(|v| format!("\"{v}\"")).collect::<Vec<_>>().join(" | "),
        "list" => "string[]".to_string(),
        "objects" => "Record<string, unknown>[]".to_string(),
        _ => "string".to_string(),
    }
}

fn typescript() -> String {
    let mut out = format!("// {HEADER}\n\n");
    let mut ids = vec![];
    for t in catalog() {
        ids.push(format!("\"{}\"", t.id()));
        let name = pascal(&t.name);
        if t.state.is_empty() {
            let _ = write!(out, "/** {} (`{}`): state, without values. */\nexport type {name}State = Record<string, never>\n\n", t.label.en, t.id());
        } else {
            let _ = write!(out, "/** {} (`{}`): state. */\nexport type {name}State = {{\n", t.label.en, t.id());
            for f in &t.state {
                let ty = ts_type(f);
                let ty = if f.optional { format!("{ty} | null") } else { ty };
                let _ = write!(out, "  /** {}{} */\n  {}: {ty}\n", f.label.en, f.unit.as_deref().map(|u| format!(" ({u})")).unwrap_or_default(), f.name);
            }
            out += "}\n\n";
        }
        for a in &t.actions {
            if a.params.is_empty() {
                let _ = write!(
                    out,
                    "/** {} (`{}`): action `{}`, without parameters. */\nexport type {name}{} = Record<string, never>\n\n",
                    t.label.en,
                    t.id(),
                    a.name,
                    pascal(&a.name)
                );
                continue;
            }
            let _ = write!(out, "/** {} (`{}`): action `{}`. */\nexport type {name}{} = {{\n", t.label.en, t.id(), a.name, pascal(&a.name));
            for p in &a.params {
                let _ = writeln!(out, "  {}{}: {}", p.name, if p.optional { "?" } else { "" }, ts_type(p));
            }
            out += "}\n\n";
        }
    }
    let _ = write!(out, "/** Traits described by this version (`trait@version`). */\nexport const TRAITS = [{}] as const\n", ids.join(", "));
    let (revisions, kinds, order) = presentation();
    let _ = write!(
        out,
        "\n/** Highest revision of each trait known to this version. */\nexport const TRAIT_REVISIONS: Record<string, number> = {{ {} }}\n",
        revisions.iter().map(|(id, r)| format!("\"{id}\": {r}")).collect::<Vec<_>>().join(", ")
    );
    let _ = write!(
        out,
        "\n/** Kind of device each trait makes (its `ui.kind`). */\nexport const TRAIT_KINDS: Record<string, string> = {{ {} }}\n",
        kinds.iter().map(|(t, k)| format!("\"{t}\": \"{k}\"")).collect::<Vec<_>>().join(", ")
    );
    let _ = write!(
        out,
        "\n/** Kinds of devices, in the order of lists (`contracts/ui.json`). */\nexport const KINDS = [{}] as const\nexport type KindId = (typeof KINDS)[number]\n",
        order.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ")
    );
    out += "\n/** A kind of device (`contracts/ui.json`): its words, the name of its icon (`ui-icons.ts`), the page that handles it. */\n";
    out += "export type KindMeta = { id: KindId; icon: string; page: string | null; label: { fr: string; en: string; es: string } }\n";
    out += "\n/** Kinds of devices, in the order of lists. */\nexport const KIND_META: KindMeta[] = [\n";
    for k in &vocabulary().kinds {
        let page = k.page.as_deref().map(|p| format!("\"{p}\"")).unwrap_or_else(|| "null".into());
        let _ = writeln!(
            out,
            "  {{ id: \"{}\", icon: \"{}\", page: {page}, label: {{ fr: {}, en: {}, es: {} }} }},",
            k.id,
            k.icon,
            json(&k.label.fr),
            json(&k.label.en),
            json(&k.label.es)
        );
    }
    out += "]\n";
    out += "\n/** The id of each trait this version reads (`light` → `light@1`): a new major version changes it here. */\nexport const TRAIT = {\n";
    for (name, id) in trait_ids() {
        let _ = writeln!(out, "  {}: \"{id}\",", camel(&name));
    }
    out += "} as const\n";
    out += "\n/** The pages of the app, with the traits (any version) whose devices give them. */\nexport const PAGE_TRAITS: Record<string, string[]> = {\n";
    for (page, traits) in page_traits() {
        let _ = writeln!(out, "  {page}: [{}],", traits.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", "));
    }
    out += "}\n";
    out
}

fn json(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

fn vocabulary() -> &'static breezone_server::traits::Vocabulary {
    breezone_server::traits::vocabulary()
}

/// Each trait name with the id this version reads (its highest major version).
fn trait_ids() -> Vec<(String, String)> {
    let mut ids: std::collections::BTreeMap<String, (u32, String)> = std::collections::BTreeMap::new();
    for t in catalog() {
        let e = ids.entry(t.name.clone()).or_insert((t.version, t.id()));
        if t.version > e.0 {
            *e = (t.version, t.id());
        }
    }
    ids.into_iter().map(|(n, (_, id))| (n, id)).collect()
}

/// Each page of the kinds (`contracts/ui.json`), with the names of the traits whose kind it handles.
fn page_traits() -> Vec<(String, Vec<String>)> {
    let mut pages: Vec<(String, Vec<String>)> = vec![];
    for k in &vocabulary().kinds {
        let Some(page) = &k.page else { continue };
        let i = match pages.iter().position(|(p, _)| p == page) {
            Some(i) => i,
            None => {
                pages.push((page.clone(), vec![]));
                pages.len() - 1
            }
        };
        for t in catalog() {
            if t.ui.as_ref().is_some_and(|u| u.kind == k.id) && !pages[i].1.contains(&t.name) {
                pages[i].1.push(t.name.clone());
            }
        }
    }
    pages
}

/// `room-air` → `ROOM_AIR`, `climate.zone` → `CLIMATE_ZONE`.
fn upper_snake(s: &str) -> String {
    s.replace(['.', '-'], "_").to_uppercase()
}

/// What the clients need of the presentation: revisions, kinds of the traits, order of the kinds.
type Presentation = (Vec<(String, u32)>, Vec<(String, String)>, Vec<String>);

fn presentation() -> Presentation {
    let revisions = catalog().iter().map(|t| (t.id(), t.revision)).collect();
    let kinds = catalog().iter().filter_map(|t| Some((t.name.clone(), t.ui.as_ref()?.kind.clone()))).collect();
    let order = breezone_server::traits::vocabulary().kinds.iter().map(|k| k.id.clone()).collect();
    (revisions, kinds, order)
}

fn kotlin_type(t: &Trait, f: &Field) -> String {
    match f.kind.as_str() {
        "bool" => "Boolean".into(),
        "integer" => "Long".into(),
        "number" => "Double".into(),
        // `ButtonPress` is the class of the action `press`: its enum is `ButtonPressValue`.
        "enum" if t.actions.iter().any(|a| pascal(&a.name) == pascal(&f.name)) => format!("{}{}Value", pascal(&t.name), pascal(&f.name)),
        "enum" => format!("{}{}", pascal(&t.name), pascal(&f.name)),
        "list" => "List<String>".into(),
        "objects" => "List<kotlinx.serialization.json.JsonObject>".into(),
        _ => "String".into(),
    }
}

/// Each class or enum of the Kotlin file is declared once (Kotlin refuses a redeclaration).
#[test]
fn kotlin_names_are_declared_once() {
    let text = kotlin();
    let mut seen = std::collections::HashSet::new();
    for line in text.lines() {
        let Some(rest) = ["data class ", "enum class ", "class "].iter().find_map(|k| line.strip_prefix(k)) else { continue };
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric()).collect();
        assert!(seen.insert(name.clone()), "{name} is declared twice");
    }
}

fn kotlin() -> String {
    let mut out = format!("// {HEADER}\n\npackage com.breezone.app.data\n\nimport kotlinx.serialization.SerialName\nimport kotlinx.serialization.Serializable\n");
    let mut ids = vec![];
    for t in catalog() {
        ids.push(format!("\"{}\"", t.id()));
        let name = pascal(&t.name);
        // Enums of the trait (state and parameters share their names).
        let mut enums: Vec<&Field> = vec![];
        for f in t.state.iter().chain(t.actions.iter().flat_map(|a| a.params.iter())) {
            if f.kind == "enum" && !enums.iter().any(|e| e.name == f.name) {
                enums.push(f);
            }
        }
        for e in enums {
            let _ = write!(out, "\n@Serializable\nenum class {} {{\n", kotlin_type(t, e));
            for v in &e.values {
                let _ = writeln!(out, "    @SerialName(\"{v}\") {},", pascal(v));
            }
            out += "}\n";
        }
        if t.state.is_empty() {
            // Kotlin has no data class without a property.
            let _ = write!(out, "\n/** {} (`{}`): state, without values. */\n@Serializable\nclass {name}State\n", t.label.en, t.id());
        } else {
            let _ = write!(out, "\n/** {} (`{}`): state. */\n@Serializable\ndata class {name}State(\n", t.label.en, t.id());
            for f in &t.state {
                let ty = kotlin_type(t, f);
                let decl = if f.optional {
                    format!("{ty}? = null")
                } else {
                    match f.kind.as_str() {
                        "bool" => format!("{ty} = false"),
                        "integer" => format!("{ty} = 0"),
                        "number" => format!("{ty} = 0.0"),
                        _ => format!("{ty}? = null"),
                    }
                };
                let _ = writeln!(out, "    val {}: {decl},", camel(&f.name));
            }
            out += ")\n";
        }
        for a in &t.actions {
            if a.params.is_empty() {
                let _ = write!(out, "\n/** {} (`{}`): action `{}`, without parameters. */\n@Serializable\nclass {name}{}\n", t.label.en, t.id(), a.name, pascal(&a.name));
                continue;
            }
            let _ = write!(out, "\n/** {} (`{}`): action `{}`. */\n@Serializable\ndata class {name}{}(\n", t.label.en, t.id(), a.name, pascal(&a.name));
            for p in &a.params {
                let _ = writeln!(out, "    val {}: {}? = null,", camel(&p.name), kotlin_type(t, p));
            }
            out += ")\n";
        }
    }
    let _ = write!(out, "\n/** Traits described by this version (`trait@version`). */\nval TRAITS = listOf({})\n", ids.join(", "));
    let (revisions, kinds, order) = presentation();
    let _ = write!(
        out,
        "\n/** Highest revision of each trait known to this version. */\nval TRAIT_REVISIONS = mapOf({})\n",
        revisions.iter().map(|(id, r)| format!("\"{id}\" to {r}")).collect::<Vec<_>>().join(", ")
    );
    let _ = write!(
        out,
        "\n/** Kind of device each trait makes (its `ui.kind`). */\nval TRAIT_KINDS = mapOf({})\n",
        kinds.iter().map(|(t, k)| format!("\"{t}\" to \"{k}\"")).collect::<Vec<_>>().join(", ")
    );
    let _ = write!(
        out,
        "\n/** Kinds of devices, in the order of lists (`contracts/ui.json`). */\nval KIND_IDS = listOf({})\n",
        order.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ")
    );
    out += "\n/** The id of each trait this version reads (`light` → `light@1`): a new major version changes it here. */\nobject TraitIds {\n";
    for (name, id) in trait_ids() {
        let _ = writeln!(out, "    const val {} = \"{id}\"", upper_snake(&name));
    }
    out += "}\n";
    out += "\n/** The pages of the app, with the traits (any version) whose devices give them. */\nval PAGE_TRAITS = mapOf(\n";
    for (page, traits) in page_traits() {
        let _ = writeln!(out, "    \"{page}\" to listOf({}),", traits.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", "));
    }
    out += ")\n";
    out
}

/// The kinds of devices of the app: an enum, with their words as resources (`kinds.xml`).
fn kotlin_kinds() -> String {
    let mut out = format!("// {HEADER}\n\npackage com.breezone.app.ui.home\n\nimport com.breezone.app.resources.*\nimport org.jetbrains.compose.resources.StringResource\n\n");
    out += "/**\n * A kind of device, as cards and lists group them (`contracts/ui.json`, the order of the web): its\n * name, the name of its icon ([uiIcon]) and the page that handles it ([AppPage.pageId]).\n */\n";
    out += "enum class DeviceKind(val id: String, val label: StringResource, val iconName: String, val pageId: String?) {\n";
    for k in &vocabulary().kinds {
        let page = k.page.as_deref().map(|p| format!("\"{p}\"")).unwrap_or_else(|| "null".into());
        let _ = writeln!(out, "    {}(\"{}\", Res.string.{}, \"{}\", {page}),", pascal(&k.id.replace('-', "_")), k.id, kind_key(&k.id), k.icon);
    }
    out += "    ;\n\n    companion object {\n        fun byId(id: String?) = entries.firstOrNull { it.id == id }\n    }\n}\n";
    out
}

fn kind_key(id: &str) -> String {
    format!("device_kind_{}", id.replace('-', "_"))
}

/// The words of the kinds, in one language, as Compose resources.
fn kind_strings(lang: &str) -> String {
    // `--` cannot be written in an XML comment.
    let mut out = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- {} -->\n<resources>\n", HEADER.replace("--test", "(test)"));
    for k in &vocabulary().kinds {
        let label = match lang {
            "en" => &k.label.en,
            "es" => &k.label.es,
            _ => &k.label.fr,
        };
        let text = label.replace('&', "&amp;").replace('<', "&lt;").replace('\'', "\\'");
        let _ = writeln!(out, "    <string name=\"{}\">{text}</string>", kind_key(&k.id));
    }
    out += "</resources>\n";
    out
}

fn check(path: PathBuf, expected: String) {
    if std::env::var("BREEZONE_WRITE_GENERATED").is_ok() {
        std::fs::write(&path, expected).unwrap();
        return;
    }
    let actual = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(actual == expected, "{} is out of date: run `BREEZONE_WRITE_GENERATED=1 cargo test --test generated` in server/", path.display());
}

#[test]
fn web_types_are_up_to_date() {
    check(repo().join("web/src/lib/traits.generated.ts"), typescript());
}

#[test]
fn mobile_types_are_up_to_date() {
    check(repo().join("mobile/shared/src/commonMain/kotlin/com/breezone/app/data/Traits.kt"), kotlin());
}

#[test]
fn mobile_kinds_are_up_to_date() {
    let app = repo().join("mobile/shared/src/commonMain");
    check(app.join("kotlin/com/breezone/app/ui/home/DeviceKind.generated.kt"), kotlin_kinds());
    for (dir, lang) in [("values", "fr"), ("values-en", "en"), ("values-es", "es")] {
        check(app.join(format!("composeResources/{dir}/kinds.xml")), kind_strings(lang));
    }
}

/// The demonstration of the app answers `GET /api/traits` with the catalog, on one line per trait.
#[test]
fn mobile_demo_catalog_is_up_to_date() {
    let mut files: Vec<_> = std::fs::read_dir(repo().join("server/contracts/traits")).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    let traits: Vec<String> = files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|p| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(p).unwrap()).unwrap().to_string())
        .collect();
    check(repo().join("mobile/shared/src/commonMain/composeResources/files/demo/traits.json"), format!("[\n{}\n]\n", traits.join(",\n")));
}

/// Every page a kind names has its traits: a kind without any would leave its page hidden.
#[test]
fn every_page_of_a_kind_has_traits() {
    for (page, traits) in page_traits() {
        assert!(!traits.is_empty(), "page {page}: no trait gives it");
    }
}
