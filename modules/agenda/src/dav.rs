//! CalDAV (RFC 4791): the calendars of an account and their events in a window.
//!
//! PROPFIND the address → the user (`current-user-principal`) → where their calendars are
//! (`calendar-home-set`) → the calendars. REPORT `calendar-query` gives the events of a window, the
//! repeated ones with their rule.

use crate::http::{send, Auth, Page};
use breezone_module_sdk::{Error, Result};
use roxmltree::{Document, Node};

/// A calendar of the account.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub url: String,
    pub name: String,
}

fn is(n: &Node<'_, '_>, name: &str) -> bool {
    n.is_element() && n.tag_name().name() == name
}

fn first<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.descendants().find(|c| is(c, name))
}

/// The address a property holds (`<current-user-principal><href>…`).
fn href(n: Node<'_, '_>, property: &str) -> Option<String> {
    first(first(n, property)?, "href")?.text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// `href` as seen from `base`: a whole address, or a path of the same server.
pub fn join(base: &str, href: &str) -> String {
    if href.contains("://") {
        return href.to_string();
    }
    let after = base.find("://").map_or(0, |i| i + 3);
    let server = base[after..].find('/').map_or(base, |i| &base[..after + i]);
    format!("{server}/{}", href.trim_start_matches('/'))
}

const PROPS: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:current-user-principal/><c:calendar-home-set/><d:displayname/><d:resourcetype/><c:supported-calendar-component-set/></d:prop></d:propfind>"#;

fn propfind(url: &str, depth: &str, auth: &Auth) -> Result<Page> {
    send("PROPFIND", url, &[("Depth", depth), ("Content-Type", "application/xml; charset=utf-8")], Some(PROPS.as_bytes()), Some(auth))
}

fn xml(page: &Page) -> Result<Document<'_>> {
    Document::parse(&page.body).map_err(|e| Error::Unreachable(format!("agenda : réponse CalDAV illisible ({e})")))
}

/// The calendars with events among the answers of a listing.
fn calendars(doc: &Document<'_>, base: &str) -> Vec<Found> {
    doc.descendants()
        .filter(|n| is(n, "response"))
        .filter(|r| first(*r, "resourcetype").is_some_and(|t| t.children().any(|c| is(&c, "calendar"))))
        .filter(|r| {
            let kinds: Vec<&str> = r.descendants().filter(|n| is(n, "comp")).filter_map(|n| n.attribute("name")).collect();
            kinds.is_empty() || kinds.iter().any(|k| k.eq_ignore_ascii_case("VEVENT"))
        })
        .filter_map(|r| {
            let path = r.children().find(|c| is(c, "href"))?.text()?.trim();
            let name = first(r, "displayname").and_then(|n| n.text()).map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Agenda");
            Some(Found { url: join(base, path), name: name.to_string() })
        })
        .collect()
}

/// The calendars of the account at `url`: its own address, the one of the user or of one calendar.
pub fn discover(url: &str, auth: &Auth) -> Result<Vec<Found>> {
    let page = match propfind(url, "0", auth) {
        // The address of the server only: where it says its calendars are (RFC 6764).
        Err(Error::Unsupported(_)) => propfind(&join(url, ".well-known/caldav"), "0", auth)?,
        other => other?,
    };
    let doc = xml(&page)?;
    let one = calendars(&doc, &page.url);
    if !one.is_empty() {
        return Ok(one);
    }
    let home = match href(doc.root(), "calendar-home-set") {
        Some(h) => join(&page.url, &h),
        None => match href(doc.root(), "current-user-principal") {
            Some(user) => {
                let page = propfind(&join(&page.url, &user), "0", auth)?;
                let home = href(xml(&page)?.root(), "calendar-home-set").ok_or_else(|| Error::Invalid("agenda : ce compte n'a pas de calendriers CalDAV".into()))?;
                join(&page.url, &home)
            }
            None => page.url.clone(),
        },
    };
    let page = propfind(&home, "1", auth)?;
    let found = calendars(&xml(&page)?, &page.url);
    if found.is_empty() {
        return Err(Error::Invalid("agenda : aucun calendrier trouvé à cette adresse".into()));
    }
    Ok(found)
}

/// The files of the events of a calendar between two times (`20261222T000000Z`).
pub fn events(url: &str, from: &str, until: &str, auth: &Auth) -> Result<Vec<String>> {
    let body = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-data/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="{from}" end="{until}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#
    );
    let page = send("REPORT", url, &[("Depth", "1"), ("Content-Type", "application/xml; charset=utf-8")], Some(body.as_bytes()), Some(auth))?;
    let doc = xml(&page)?;
    // The text may come in several pieces (CDATA).
    let files = doc.descendants().filter(|n| is(n, "calendar-data")).map(|n| n.children().filter_map(|c| c.text()).collect::<String>());
    Ok(files.filter(|f| !f.trim().is_empty()).collect())
}
