//! The radio containers of Breezone, for someone who moves in from another box: whether each one the
//! home needs is there and set up. Told from the folder they share and the modules added, never by
//! asking the network: the box they leave may answer on the same machine.

use crate::db;
use crate::error::ApiResult;
use crate::import::mapping::{module_of, Radio as Network};
use crate::import::report::Radios;
use crate::AppState;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Radio {
    /// Its container was not found.
    Missing,
    /// Its container is there and waits to be set up.
    Waiting,
    Ready,
}

/// `None`: this home has no use for it.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Containers {
    pub zigbee: Option<Radio>,
    pub zwave: Option<Radio>,
    pub matter: Option<Radio>,
    /// The routes to the Thread networks, for the Matter devices that are on one.
    pub thread: Option<Radio>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Wanted {
    pub zigbee: bool,
    pub zwave: bool,
    pub matter: bool,
}

impl From<&Radios> for Wanted {
    fn from(r: &Radios) -> Self {
        Wanted { zigbee: r.zigbee2mqtt + r.zha > 0, zwave: r.zwave_js > 0, matter: r.matter > 0 }
    }
}

fn there(folder: &Path, name: &str) -> bool {
    folder.join(name).exists()
}

fn state(present: bool, set_up: bool) -> Radio {
    match (set_up, present) {
        (true, _) => Radio::Ready,
        (false, true) => Radio::Waiting,
        (false, false) => Radio::Missing,
    }
}

pub async fn of(app: &AppState, wanted: Wanted) -> ApiResult<Containers> {
    if !(wanted.zigbee || wanted.zwave || wanted.matter) {
        return Ok(Containers::default());
    }
    let sources = db::list_sources(&app.db).await?;
    // Reached by a module already: its container may be one Breezone does not know of.
    let added = |network| module_of(network).is_some_and(|m| sources.iter().any(|s| s.enabled && s.driver == m));
    let (zigbee, zwave, thread) = (super::zigbee::folder(), super::zwave::folder(), super::thread::folder());
    // The Matter server shares no folder; the service of the Thread routes comes with it.
    let routes = there(&thread, "ready");
    Ok(Containers {
        // Set up, and its module still to be added: not ready yet.
        zigbee: wanted.zigbee.then(|| state(there(&zigbee, "ready"), added(Network::Zigbee2mqtt))),
        zwave: wanted.zwave.then(|| state(there(&zwave, "ready"), there(&zwave, "ready") && there(&zwave, "configured"))),
        matter: wanted.matter.then(|| state(routes, added(Network::Matter))),
        thread: wanted.matter.then_some(if routes { Radio::Ready } else { Radio::Missing }),
    })
}
