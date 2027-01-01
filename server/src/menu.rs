//! The menu of an installation: its administrators order its sections, hide some, and add
//! dashboards of their own to it, for everyone. A section is told by an id the clients define
//! ("lights", "module:ambiance/ambiance"…): one they add later, not listed here yet, keeps its
//! usual place. Hiding a section takes it out of the menu, nothing more: it gives or takes no right.
//!
//! A dashboard added is a page of the installation like the others (see `dashboard`): its id is
//! the page its layouts are kept under. Each user may also add some for themselves (`mine`), kept
//! apart, after the others: no one else sees them, administrators included.

use crate::error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const MAX_ITEMS: usize = 200;
const MAX_BOARDS: usize = 30;
const MAX_NAME: usize = 60;
const BOARD: &str = "board_";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    #[serde(default)]
    pub hidden: bool,
    /// Of a dashboard added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<Board>,
    /// A dashboard of the user's own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mine: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Board {
    pub name: String,
    /// The name of an icon the clients know (one they do not gets a common one).
    pub icon: String,
}

/// An entry as a client sends it: what a dashboard is called is changed apart.
#[derive(Debug, Deserialize)]
pub struct Place {
    pub id: String,
    #[serde(default)]
    pub hidden: bool,
}

pub fn is_board(id: &str) -> bool {
    id.starts_with(BOARD)
}

fn section_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 120 && id.chars().all(|c| c.is_ascii_alphanumeric() || "_-:/.".contains(c))
}

/// The entries in the order asked. A dashboard is neither made nor lost here: one that is gone is
/// left out, one the client did not know of goes last.
pub fn arrange(kept: &[Item], places: Vec<Place>) -> ApiResult<Vec<Item>> {
    if places.len() > MAX_ITEMS {
        return Err(ApiError::bad_request(format!("at most {MAX_ITEMS} entries")));
    }
    let mut seen = HashSet::new();
    let mut items = Vec::with_capacity(places.len());
    for Place { id, hidden } in places {
        if !section_ok(&id) || !seen.insert(id.clone()) {
            return Err(ApiError::bad_request(format!("unknown or repeated entry: {id}")));
        }
        match kept.iter().find(|k| k.id == id && k.board.is_some()) {
            Some(k) => items.push(Item { hidden, ..k.clone() }),
            None if !is_board(&id) => items.push(Item { id, hidden, board: None, mine: false }),
            None => {}
        }
    }
    items.extend(kept.iter().filter(|k| k.board.is_some() && !seen.contains(&k.id)).cloned());
    Ok(items)
}

pub fn check_board(board: Board) -> ApiResult<Board> {
    let name = board.name.trim().to_string();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(ApiError::bad_request(crate::text!(
            "le nom doit avoir de 1 à 60 caractères",
            "the name must have 1 to 60 characters",
            "el nombre debe tener de 1 a 60 caracteres"
        )));
    }
    if board.icon.is_empty() || board.icon.len() > 40 || !board.icon.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(ApiError::bad_request("unknown icon"));
    }
    Ok(Board { name, icon: board.icon })
}

/// A new dashboard, last in the menu; `mine`: for one user only.
pub fn add_board(items: &mut Vec<Item>, board: Board, mine: bool) -> ApiResult<Item> {
    let board = check_board(board)?;
    if items.iter().filter(|i| i.board.is_some()).count() >= MAX_BOARDS {
        return Err(ApiError::bad_request(crate::text!("30 tableaux de bord au plus", "at most 30 dashboards", "30 paneles como máximo")));
    }
    let item = Item { id: format!("{BOARD}{}", hex::encode(rand::random::<[u8; 6]>())), hidden: false, board: Some(board), mine };
    items.push(item.clone());
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(id: &str, hidden: bool) -> Place {
        Place { id: id.into(), hidden }
    }

    #[test]
    fn arranging_neither_makes_nor_loses_a_dashboard() {
        let mut kept = Vec::new();
        let a = add_board(&mut kept, Board { name: " Soirée ".into(), icon: "moon".into() }, false).unwrap();
        let b = add_board(&mut kept, Board { name: "Matin".into(), icon: "sun".into() }, false).unwrap();
        assert_eq!(a.board.as_ref().unwrap().name, "Soirée");
        // Asked by a page that did not know of the second yet.
        let items = arrange(&kept, vec![place("lights", true), place(&a.id, false), place("board_gone", false)]).unwrap();
        assert_eq!(items.iter().map(|i| (i.id.as_str(), i.hidden)).collect::<Vec<_>>(), [("lights", true), (a.id.as_str(), false), (b.id.as_str(), false)]);
        assert_eq!(items[1].board, a.board);
    }

    #[test]
    fn refuses_what_is_not_a_menu() {
        assert!(arrange(&[], vec![place("lights", false), place("lights", true)]).is_err(), "twice");
        assert!(arrange(&[], vec![place("a b", false)]).is_err());
        assert!(check_board(Board { name: "  ".into(), icon: "moon".into() }).is_err());
        assert!(check_board(Board { name: "Soirée".into(), icon: "<svg>".into() }).is_err());
    }
}
